mod elicitation;

use krad_domain::{AcpPermissionOption, ToolCall};
use std::collections::HashMap;
use tracing::debug;

use crate::acp::connection::Responder as Reply;
use crate::acp::elicitation::CreateElicitationResponse;
use crate::acp::permission::{
    PermissionOption, RequestPermissionOutcome, RequestPermissionResponse,
};
use crate::control::{AskAnswer, AskKind, Responder, ToolAsk};
pub(super) use elicitation::Form;

#[derive(Debug)]
enum Waiting {
    Permission(Reply<RequestPermissionResponse>),
    Elicitation {
        form: Form,
        reply: Reply<CreateElicitationResponse>,
    },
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

impl Asks {
    pub(super) fn asked(
        &mut self,
        tool: ToolCall,
        options: Vec<PermissionOption>,
        reply: Reply<RequestPermissionResponse>,
    ) -> ToolAsk {
        let ask = self.next;
        self.next += 1;
        self.waiting.insert(ask, Waiting::Permission(reply));
        ToolAsk {
            responder: Responder::Acp { ask },
            kind: AskKind::AcpPermission {
                tool,
                options: options.into_iter().map(option).collect(),
            },
        }
    }

    pub(super) fn questioned(
        &mut self,
        form: Form,
        reply: Reply<CreateElicitationResponse>,
    ) -> ToolAsk {
        let ask = self.next;
        self.next += 1;
        let kind = AskKind::Questions(form.questions.clone());
        self.waiting
            .insert(ask, Waiting::Elicitation { form, reply });
        ToolAsk {
            responder: Responder::Acp { ask },
            kind,
        }
    }

    pub(super) fn plan(&mut self, plan: String) -> ToolAsk {
        let ask = self.next;
        self.next += 1;
        ToolAsk {
            responder: Responder::Acp { ask },
            kind: AskKind::Plan { plan },
        }
    }

    pub(super) fn answer(&mut self, ask: &ToolAsk, answer: &AskAnswer) -> AnswerOutcome {
        let Responder::Acp { ask: id } = ask.responder else {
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
            Waiting::Permission(reply) => {
                reply.reply(&RequestPermissionResponse {
                    outcome: outcome(&ask.kind, answer),
                });
                AnswerOutcome::Done
            }
            Waiting::Elicitation { form, reply } => match form.answer(answer) {
                Ok(response) => {
                    reply.reply(&response);
                    AnswerOutcome::Done
                }
                Err(error) => {
                    let questions = form.reasked(&error);
                    self.waiting
                        .insert(id, Waiting::Elicitation { form, reply });
                    AnswerOutcome::Invalid(Box::new(ToolAsk {
                        responder: Responder::Acp { ask: id },
                        kind: AskKind::Questions(questions),
                    }))
                }
            },
        }
    }

    pub(super) fn cancel_all(&mut self) {
        for (_, waiting) in self.waiting.drain() {
            match waiting {
                Waiting::Permission(reply) => reply.reply(&RequestPermissionResponse {
                    outcome: RequestPermissionOutcome::Cancelled,
                }),
                Waiting::Elicitation { reply, .. } => {
                    reply.reply(&CreateElicitationResponse::Cancel);
                }
            }
        }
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
