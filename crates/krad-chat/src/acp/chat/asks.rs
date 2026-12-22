mod elicitation;

use krad_domain::{AcpPermissionOption, ToolCall};
use std::collections::HashMap;
use tracing::debug;

use crate::acp::connection::Responder as Reply;
use crate::acp::elicitation::CreateElicitationResponse;
use crate::acp::ids::SessionId;
use crate::acp::permission::{
    PermissionOption, RequestPermissionOutcome, RequestPermissionResponse,
};
use crate::acp::rpc::RequestId;
use crate::control::{AskAnswer, AskKind, Responder, ToolAsk};
pub(super) use elicitation::Form;

#[derive(Debug)]
enum Waiting {
    Permission {
        kind: AskKind,
        reply: Reply<RequestPermissionResponse>,
        request_id: Option<RequestId>,
        owner: Option<SessionId>,
    },
    Elicitation {
        form: Form,
        kind: AskKind,
        reply: Reply<CreateElicitationResponse>,
        request_id: Option<RequestId>,
        owner: Option<SessionId>,
    },
}

impl Waiting {
    fn owner(&self) -> Option<&SessionId> {
        match self {
            Self::Permission { owner, .. } | Self::Elicitation { owner, .. } => owner.as_ref(),
        }
    }

    fn request_id(&self) -> Option<&RequestId> {
        match self {
            Self::Permission { request_id, .. } | Self::Elicitation { request_id, .. } => {
                request_id.as_ref()
            }
        }
    }

    fn answer_cancelled(self) -> AskKind {
        match self {
            Self::Permission { kind, reply, .. } => {
                reply.reply(&RequestPermissionResponse {
                    outcome: RequestPermissionOutcome::Cancelled,
                });
                kind
            }
            Self::Elicitation { kind, reply, .. } => {
                reply.reply(&CreateElicitationResponse::Cancel);
                kind
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum AnswerOutcome {
    Done,
    Invalid(Box<ToolAsk>),
}

#[derive(Debug, Default)]
pub(super) struct Asks {
    next: u64,
    waiting: HashMap<u64, Waiting>,
}

fn option(offered: PermissionOption) -> AcpPermissionOption {
    AcpPermissionOption {
        id: offered.option_id,
        name: offered.name,
        kind: offered.kind,
    }
}

fn outcome(kind: &AskKind, answer: &AskAnswer) -> RequestPermissionOutcome {
    let AskKind::AcpPermission { options, .. } = kind else {
        return RequestPermissionOutcome::Cancelled;
    };
    match answer {
        AskAnswer::Chosen(id) if options.iter().any(|option| &option.id == id) => {
            RequestPermissionOutcome::Selected {
                option_id: id.clone(),
            }
        }
        AskAnswer::Chosen(_)
        | AskAnswer::Allow
        | AskAnswer::AllowAlways
        | AskAnswer::Deny { .. }
        | AskAnswer::ApprovePlan { .. }
        | AskAnswer::Answers(_) => RequestPermissionOutcome::Cancelled,
    }
}

fn withdrawn(id: u64, child: bool, kind: AskKind) -> ToolAsk {
    ToolAsk {
        responder: Responder::Acp { ask: id, child },
        kind,
    }
}

impl Asks {
    pub(super) fn asked(
        &mut self,
        tool: ToolCall,
        options: Vec<PermissionOption>,
        reply: Reply<RequestPermissionResponse>,
        owner: Option<SessionId>,
    ) -> ToolAsk {
        let ask = self.next;
        self.next += 1;
        let kind = AskKind::AcpPermission {
            tool,
            options: options.into_iter().map(option).collect(),
        };
        let request_id = reply.request_id().cloned();
        let child = owner.is_some();
        self.waiting.insert(
            ask,
            Waiting::Permission {
                kind: kind.clone(),
                reply,
                request_id,
                owner,
            },
        );
        withdrawn(ask, child, kind)
    }

    pub(super) fn questioned(
        &mut self,
        form: Form,
        reply: Reply<CreateElicitationResponse>,
        owner: Option<SessionId>,
    ) -> ToolAsk {
        let ask = self.next;
        self.next += 1;
        let kind = AskKind::Questions(form.questions.clone());
        let request_id = reply.request_id().cloned();
        let child = owner.is_some();
        self.waiting.insert(
            ask,
            Waiting::Elicitation {
                form,
                kind: kind.clone(),
                reply,
                request_id,
                owner,
            },
        );
        withdrawn(ask, child, kind)
    }

    pub(super) fn plan(&mut self, plan: String) -> ToolAsk {
        let ask = self.next;
        self.next += 1;
        withdrawn(ask, false, AskKind::Plan { plan })
    }

    pub(super) fn answer(&mut self, ask: &ToolAsk, answer: &AskAnswer) -> AnswerOutcome {
        let Responder::Acp { ask: id, .. } = ask.responder else {
            return AnswerOutcome::Done;
        };
        let Some(waiting) = self.waiting.remove(&id) else {
            debug!(
                ask = id,
                "an answer came for an ACP ask that is no longer open"
            );
            return AnswerOutcome::Done;
        };
        match waiting {
            Waiting::Permission { kind, reply, .. } => {
                reply.reply(&RequestPermissionResponse {
                    outcome: outcome(&kind, answer),
                });
                AnswerOutcome::Done
            }
            Waiting::Elicitation {
                form,
                reply,
                owner,
                request_id,
                ..
            } => match form.answer(answer) {
                Ok(response) => {
                    reply.reply(&response);
                    AnswerOutcome::Done
                }
                Err(error) => {
                    let questions = form.reasked(&error);
                    let kind = AskKind::Questions(questions);
                    let child = owner.is_some();
                    self.waiting.insert(
                        id,
                        Waiting::Elicitation {
                            form,
                            kind: kind.clone(),
                            reply,
                            request_id,
                            owner,
                        },
                    );
                    AnswerOutcome::Invalid(Box::new(withdrawn(id, child, kind)))
                }
            },
        }
    }

    fn withdraw(&mut self, keep: impl Fn(Option<&SessionId>) -> bool) -> Vec<ToolAsk> {
        let ids: Vec<u64> = self
            .waiting
            .iter()
            .filter(|(_, waiting)| keep(waiting.owner()))
            .map(|(id, _)| *id)
            .collect();
        let mut asks = Vec::with_capacity(ids.len());
        for id in ids {
            let Some(waiting) = self.waiting.remove(&id) else {
                continue;
            };
            let child = waiting.owner().is_some();
            let kind = waiting.answer_cancelled();
            asks.push(withdrawn(id, child, kind));
        }
        asks
    }

    pub(super) fn cancel_parent(&mut self) -> Vec<ToolAsk> {
        self.withdraw(|owner| owner.is_none())
    }

    pub(super) fn cancel_child(&mut self, child: &SessionId) -> Vec<ToolAsk> {
        self.withdraw(|owner| owner == Some(child))
    }

    pub(super) fn cancel_all(&mut self) -> Vec<ToolAsk> {
        self.withdraw(|_| true)
    }

    pub(super) fn cancel_request(&mut self, request_id: &RequestId) -> Option<ToolAsk> {
        let id = self
            .waiting
            .iter()
            .find_map(|(id, waiting)| (waiting.request_id() == Some(request_id)).then_some(*id))?;
        let waiting = self.waiting.remove(&id)?;
        let child = waiting.owner().is_some();
        let kind = waiting.answer_cancelled();
        Some(withdrawn(id, child, kind))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{AcpPermissionKind, AcpPermissionOptionId};

    fn options() -> Vec<AcpPermissionOption> {
        [
            ("once", AcpPermissionKind::AllowOnce),
            ("always", AcpPermissionKind::AllowAlways),
            ("no", AcpPermissionKind::RejectOnce),
        ]
        .into_iter()
        .map(|(id, kind)| AcpPermissionOption {
            id: AcpPermissionOptionId(id.to_owned()),
            name: id.to_owned(),
            kind,
        })
        .collect()
    }

    fn kind() -> AskKind {
        AskKind::AcpPermission {
            tool: ToolCall {
                id: None,
                name: "write".to_owned(),
                kind: krad_domain::ToolKind::Edit,
                summary: String::new(),
                edits: Vec::new(),
            },
            options: options(),
        }
    }

    fn selected(id: &str) -> RequestPermissionOutcome {
        RequestPermissionOutcome::Selected {
            option_id: AcpPermissionOptionId(id.to_owned()),
        }
    }

    #[test]
    fn a_chosen_option_is_sent_back_and_answers_that_name_no_option_cancel() {
        let chosen = AskAnswer::Chosen(AcpPermissionOptionId("always".to_owned()));
        assert_eq!(outcome(&kind(), &chosen), selected("always"));
        for unnamed in [
            AskAnswer::Allow,
            AskAnswer::Deny {
                message: String::new(),
            },
        ] {
            assert_eq!(
                outcome(&kind(), &unnamed),
                RequestPermissionOutcome::Cancelled
            );
        }
    }

    #[test]
    fn an_option_the_agent_did_not_offer_cancels() {
        let foreign = AskAnswer::Chosen(AcpPermissionOptionId("other".to_owned()));
        assert_eq!(
            outcome(&kind(), &foreign),
            RequestPermissionOutcome::Cancelled
        );
        assert_eq!(
            outcome(
                &AskKind::Plan {
                    plan: String::new()
                },
                &AskAnswer::Allow
            ),
            RequestPermissionOutcome::Cancelled
        );
    }
}
