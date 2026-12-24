use agent_client_protocol_schema::v1::{CancelNotification, PromptRequest, StopReason};
use krad_domain::{AcpModelId, ChatEvent, ModelId, Prompt, ReportedUsage, UsageReport};
use tracing::debug;

use super::super::asks::AnswerOutcome;
use super::super::prompt::prompt_blocks;
use super::super::{settle_later, Answered};
use super::choosing::{ModelWish, WantedModel};
use super::pending::Confirmation;
use super::planning::Planning;
use super::{Author, Flow, PromptPrefix, Queued, Worker, CHOICE_REFUSED_TEXT};
use crate::content::instructions::with_instructions;
use crate::harness::acp::connection::AcpError;
use crate::harness::acp::prompt::{PromptResponse, TurnUsage};
use crate::live::control::{AcpEvent, AskKind, LiveEvent};
use crate::live::{AcpOrder, Order};

const REFUSAL_TEXT: &str = "the agent refused to go on with this request";
const MAX_TOKENS_TEXT: &str = "the agent stopped at its token limit";
const MAX_TURNS_TEXT: &str = "the agent stopped at its limit of model requests for one turn";

impl<S: FnMut(LiveEvent)> Worker<S> {
    pub(super) fn order(&mut self, order: Order) -> Flow {
        match order {
            Order::Send(prompt) => {
                self.queue.push_back(Queued {
                    prompt,
                    author: Author::User,
                });
                self.next_prompt();
            }
            Order::Interrupt => self.interrupt(),
            Order::Model(model) => {
                self.choose_model(WantedModel {
                    id: AcpModelId(model.as_str().to_owned()),
                    wish: ModelWish::Asked,
                });
            }
            Order::Acp(AcpOrder::Mode(mode)) => {
                self.choose_mode(mode);
            }
            Order::Acp(AcpOrder::Option(option, value)) => {
                self.choose_option(&option, value);
            }
            Order::Acp(AcpOrder::SignIn(method)) => return self.sign_in(method),
            Order::Acp(AcpOrder::Title { title, request }) => {
                self.set_title(title, request);
            }
            Order::Answer(ask, answer) if matches!(ask.kind, AskKind::Plan { .. }) => {
                let outcome = ask.kind.outcome(answer.verdict(&ask.kind));
                (self.sink)(LiveEvent::Answered { ask, outcome });
                self.plan_answered(&answer);
            }
            Order::Answer(ask, answer) => match self.asks.answer(&ask, &answer) {
                AnswerOutcome::Done(outcome) => {
                    (self.sink)(LiveEvent::Answered { ask, outcome });
                }
                AnswerOutcome::Invalid(again) => (self.sink)(LiveEvent::Ask(again)),
            },
            Order::Rewind(request) => {
                let outcome = self.rewind(&request);
                if self.stop_requested {
                    return Flow::Stop;
                }
                (self.sink)(LiveEvent::Rewound(outcome));
            }
            Order::Effort(effort) => self.choose_effort(effort),
            Order::Mode(permission) => self.choose_permission(permission),
        }
        Flow::Go
    }

    pub(super) fn interrupt(&mut self) {
        self.drop_plan();
        if let Some(session) = self.session.clone().filter(|_| self.prompting > 0) {
            self.connection.cancel(&CancelNotification::new(session));
        }
        let withdrawn = self.asks.cancel_parent();
        for ask in withdrawn {
            (self.sink)(LiveEvent::Withdrawn(Box::new(ask)));
        }
    }

    pub(super) fn takes_prompts(&self) -> bool {
        self.prompting == 0 || self.capabilities.hears_mid_turn()
    }

    pub(super) fn next_prompt(&mut self) {
        while self.takes_prompts()
            && !self.replay.active()
            && self.settling.is_empty()
            && self.signing_in.is_none()
            && self.opening.is_none()
        {
            let Some(session) = self.session.clone() else {
                return;
            };
            let Some(Queued { prompt, author }) = self.queue.pop_front() else {
                return;
            };
            let prefix = self.prefix == PromptPrefix::Pending;
            let prompt = Prompt {
                text: if prefix {
                    with_instructions(self.launch.instructions.as_deref(), &prompt.text)
                } else {
                    prompt.text
                },
                mentions: prompt.mentions,
            };
            match prompt_blocks(&prompt, &self.launch.runner, &self.capabilities) {
                Ok(blocks) => {
                    if prefix {
                        self.prefix = PromptPrefix::Done;
                    }
                    self.prompting += 1;
                    if author == Author::User {
                        if let Some(point) = self.point_before_prompt() {
                            self.emit(ChatEvent::Prompted(point));
                        }
                    }
                    let pending = self.connection.prompt(&PromptRequest::new(session, blocks));
                    settle_later(pending, &self.inbound, Answered::Prompted);
                }
                Err(error) => self.emit(ChatEvent::Error(error.to_string())),
            }
        }
    }

    pub(super) fn answered(&mut self, answered: Answered) {
        let ticket = match &answered {
            Answered::ModeSet(ticket, ..)
            | Answered::ModelSet(ticket, ..)
            | Answered::Configured(ticket, _) => Some(*ticket),
            Answered::Prompted(_) | Answered::AuthStatus(_) => None,
        };
        if let Some(ticket) = ticket {
            self.pending.answered(ticket);
        }
        self.take_answer(answered);
        if let Some(at) = self
            .settling
            .iter()
            .position(|settling| Some(*settling) == ticket)
        {
            self.settling.remove(at);
            self.next_prompt();
        }
    }

    pub(super) fn take_answer(&mut self, answered: Answered) {
        match answered {
            Answered::Prompted(outcome) => self.prompted(outcome),
            Answered::ModeSet(ticket, mode, Ok(_)) => {
                if self.pending.is_newest(Confirmation::Mode, ticket) {
                    self.confirmed.mode_is(mode);
                }
                self.show_choices();
                self.modes_changed();
            }
            Answered::ModelSet(ticket, model, Ok(_)) => {
                if self.pending.is_newest(Confirmation::Model, ticket)
                    && self.confirmed.model_is(model).is_some()
                {
                    self.show_choices();
                    self.choices_changed();
                }
            }
            Answered::Configured(ticket, Ok(configured)) => {
                if self.pending.is_newest(Confirmation::Options, ticket) {
                    self.confirmed.configure(&configured.config_options);
                }
                self.show_choices();
                self.choices_changed();
            }
            Answered::ModeSet(_, _, Err(error))
            | Answered::ModelSet(_, _, Err(error))
            | Answered::Configured(_, Err(error)) => {
                self.show_choices();
                self.choices_changed();
                let text = self.failure_text(&error);
                self.notice(format!("{CHOICE_REFUSED_TEXT}: {text}"));
            }
            Answered::AuthStatus(Ok(status)) => {
                (self.sink)(LiveEvent::Acp(AcpEvent::AuthStatus {
                    status,
                    can_logout: self.capabilities.auth.logout.is_offered(),
                }));
            }
            Answered::AuthStatus(Err(error)) => {
                let code = match &error {
                    AcpError::Refused(refusal) => Some(refusal.code),
                    _ => None,
                };
                debug!(?code, "the ACP agent did not report its sign-in status");
            }
        }
    }

    pub(super) fn prompted(&mut self, outcome: Result<PromptResponse, AcpError>) {
        self.prompting = self.prompting.saturating_sub(1);
        if self.prompting > 0 {
            self.overtaken(outcome);
            return;
        }
        let withdrawn = self.asks.cancel_parent();
        for ask in withdrawn {
            (self.sink)(LiveEvent::Withdrawn(Box::new(ask)));
        }
        self.flush_all_children();
        self.refresh_terminals();
        for event in self.translator.turn_ended() {
            (self.sink)(event);
        }
        let turn_usage = outcome.as_ref().ok().and_then(|response| response.usage);
        if let Some(usage) = turn_usage.filter(|_| !self.translator.reports_cost()) {
            self.spent(usage);
        }
        let finished =
            matches!(&outcome, Ok(response) if response.stop_reason == StopReason::EndTurn);
        if finished && self.ask_about_plan() {
            return;
        }
        self.planning = Planning::Idle;
        match outcome {
            Ok(response) => match response.stop_reason {
                StopReason::MaxTokens => self.ended_early(MAX_TOKENS_TEXT),
                StopReason::MaxTurnRequests => self.ended_early(MAX_TURNS_TEXT),
                StopReason::Refusal => self.emit(ChatEvent::Error(REFUSAL_TEXT.to_owned())),
                _ => self.emit(ChatEvent::Done),
            },
            Err(AcpError::Gone) => {
                self.gone = true;
                return;
            }
            Err(AcpError::Cancelled) => self.emit(ChatEvent::Done),
            Err(error) => self.emit(ChatEvent::Error(error.to_string())),
        }
        self.next_prompt();
    }

    pub(super) fn overtaken(&mut self, outcome: Result<PromptResponse, AcpError>) {
        match outcome {
            Ok(response) => {
                if let Some(usage) = response.usage.filter(|_| !self.translator.reports_cost()) {
                    self.spent(usage);
                }
                self.emit(ChatEvent::Done);
            }
            Err(AcpError::Gone) => {
                self.gone = true;
            }
            Err(AcpError::Cancelled) => self.emit(ChatEvent::Done),
            Err(error) => self.emit(ChatEvent::Error(error.to_string())),
        }
    }

    pub(super) fn spent(&mut self, usage: TurnUsage) {
        let model = self
            .choices
            .models
            .as_ref()
            .and_then(|models| ModelId::parse(&models.offer.current.0));
        (self.sink)(LiveEvent::Spent(UsageReport::Added(ReportedUsage {
            tokens: usage.into(),
            cost: None,
            model,
        })));
    }

    pub(super) fn ended_early(&mut self, text: &str) {
        self.notice(text.to_owned());
        self.emit(ChatEvent::Done);
    }
}
