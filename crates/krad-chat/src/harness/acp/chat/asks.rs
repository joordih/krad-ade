mod elicitation;
mod pick;

use agent_client_protocol_schema::v1::{
    CreateElicitationResponse, ElicitationAction, PermissionOption, RequestPermissionOutcome,
    RequestPermissionResponse, SelectedPermissionOutcome,
};
use krad_domain::{AcpPermissionKind, AcpPermissionOption, AskOutcome, AskVerdict, ToolCall};
use std::collections::{HashMap, HashSet};
use tracing::debug;

use crate::harness::acp::connection::Responder as Reply;
use crate::harness::acp::elicitation::{accepted_without_content, cancelled};
use crate::harness::acp::ids::{
    domain_permission_option_id, permission_kind, wire_permission_option_id,
};
use crate::harness::acp::rpc::RequestId;
use crate::live::control::{AskAnswer, AskKind, ToolAsk};
use crate::live::responder::Responder;
pub(super) use elicitation::Form;
use pick::{NotOffered, Pick};

pub(super) fn cancelled_permission() -> RequestPermissionResponse {
    RequestPermissionResponse::new(RequestPermissionOutcome::Cancelled)
}

pub(super) fn selected_permission(
    id: &krad_domain::AcpPermissionOptionId,
) -> RequestPermissionResponse {
    RequestPermissionResponse::new(RequestPermissionOutcome::Selected(
        SelectedPermissionOutcome::new(wire_permission_option_id(id)),
    ))
}

#[derive(Debug)]
enum Waiting {
    Permission {
        kind: AskKind,
        reply: Reply<RequestPermissionResponse>,
        request_id: Option<RequestId>,
        owner: Option<agent_client_protocol_schema::v1::SessionId>,
    },
    Pick {
        pick: Pick,
        kind: AskKind,
        reply: Reply<RequestPermissionResponse>,
        request_id: Option<RequestId>,
        owner: Option<agent_client_protocol_schema::v1::SessionId>,
    },
    Elicitation {
        form: Form,
        kind: AskKind,
        reply: Reply<CreateElicitationResponse>,
        request_id: Option<RequestId>,
        owner: Option<agent_client_protocol_schema::v1::SessionId>,
    },
    Url {
        elicitation_id: String,
        kind: AskKind,
        reply: Reply<CreateElicitationResponse>,
        request_id: Option<RequestId>,
        owner: Option<agent_client_protocol_schema::v1::SessionId>,
    },
}

impl Waiting {
    fn owner(&self) -> Option<&agent_client_protocol_schema::v1::SessionId> {
        match self {
            Self::Permission { owner, .. }
            | Self::Pick { owner, .. }
            | Self::Elicitation { owner, .. }
            | Self::Url { owner, .. } => owner.as_ref(),
        }
    }

    fn request_id(&self) -> Option<&RequestId> {
        match self {
            Self::Permission { request_id, .. }
            | Self::Pick { request_id, .. }
            | Self::Elicitation { request_id, .. }
            | Self::Url { request_id, .. } => request_id.as_ref(),
        }
    }

    fn answer_cancelled(self) -> AskKind {
        match self {
            Self::Permission { kind, reply, .. } | Self::Pick { kind, reply, .. } => {
                reply.reply(&cancelled_permission());
                kind
            }
            Self::Elicitation { kind, reply, .. } | Self::Url { kind, reply, .. } => {
                reply.reply(&cancelled());
                kind
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum AnswerOutcome {
    Done(AskOutcome),
    Invalid(Box<ToolAsk>),
}

#[derive(Debug, Default)]
pub(super) struct Asks {
    next: u64,
    waiting: HashMap<u64, Waiting>,
    accepted_urls: HashSet<String>,
}

pub(super) enum LinkComplete {
    Withdrawn(Box<ToolAsk>),
    Completed,
}

fn option(offered: PermissionOption) -> AcpPermissionOption {
    AcpPermissionOption {
        id: domain_permission_option_id(&offered.option_id),
        name: offered.name,
        kind: permission_kind(offered.kind),
    }
}

fn outcome(kind: &AskKind, answer: &AskAnswer) -> RequestPermissionOutcome {
    let AskKind::AcpPermission { options, .. } = kind else {
        return RequestPermissionOutcome::Cancelled;
    };
    match answer {
        AskAnswer::Chosen(id) if options.iter().any(|option| &option.id == id) => {
            RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(
                wire_permission_option_id(id),
            ))
        }
        AskAnswer::Chosen(_)
        | AskAnswer::Allow
        | AskAnswer::AllowAlways
        | AskAnswer::Deny { .. }
        | AskAnswer::ApprovePlan { .. }
        | AskAnswer::Answers(_) => RequestPermissionOutcome::Cancelled,
    }
}

fn permission_verdict(kind: &AskKind, reply: &RequestPermissionOutcome) -> AskVerdict {
    match reply {
        RequestPermissionOutcome::Selected(selected) => {
            let AskKind::AcpPermission { options, .. } = kind else {
                return AskVerdict::Cancelled;
            };
            let option_id = domain_permission_option_id(&selected.option_id);
            match options
                .iter()
                .find(|option| option.id == option_id)
                .map(|option| option.kind)
            {
                Some(AcpPermissionKind::AllowOnce) => AskVerdict::Allowed,
                Some(AcpPermissionKind::AllowAlways) => AskVerdict::AllowedAlways,
                Some(AcpPermissionKind::RejectOnce | AcpPermissionKind::RejectAlways) | None => {
                    AskVerdict::Denied
                }
            }
        }
        _ => AskVerdict::Cancelled,
    }
}

fn elicitation_verdict(response: &CreateElicitationResponse) -> AskVerdict {
    match response.action {
        ElicitationAction::Accept(_) => AskVerdict::Answered,
        ElicitationAction::Decline => AskVerdict::Denied,
        _ => AskVerdict::Cancelled,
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
        owner: Option<agent_client_protocol_schema::v1::SessionId>,
    ) -> ToolAsk {
        let ask = self.next;
        self.next += 1;
        let options: Vec<AcpPermissionOption> = options.into_iter().map(option).collect();
        let request_id = reply.request_id().cloned();
        let child = owner.is_some();
        let (kind, waiting) = if let Some(pick) = Pick::from_permission(&tool, &options) {
            let kind = pick.kind();
            let waiting = Waiting::Pick {
                pick,
                kind: kind.clone(),
                reply,
                request_id,
                owner,
            };
            (kind, waiting)
        } else {
            let kind = AskKind::AcpPermission { tool, options };
            let waiting = Waiting::Permission {
                kind: kind.clone(),
                reply,
                request_id,
                owner,
            };
            (kind, waiting)
        };
        self.waiting.insert(ask, waiting);
        withdrawn(ask, child, kind)
    }

    pub(super) fn questioned(
        &mut self,
        form: Form,
        reply: Reply<CreateElicitationResponse>,
        owner: Option<agent_client_protocol_schema::v1::SessionId>,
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

    pub(super) fn linked(
        &mut self,
        kind: AskKind,
        elicitation_id: String,
        reply: Reply<CreateElicitationResponse>,
        owner: Option<agent_client_protocol_schema::v1::SessionId>,
    ) -> ToolAsk {
        let ask = self.next;
        self.next += 1;
        let request_id = reply.request_id().cloned();
        let child = owner.is_some();
        self.waiting.insert(
            ask,
            Waiting::Url {
                elicitation_id,
                kind: kind.clone(),
                reply,
                request_id,
                owner,
            },
        );
        withdrawn(ask, child, kind)
    }

    pub(super) fn has_active_link(&self) -> bool {
        !self.accepted_urls.is_empty()
            || self
                .waiting
                .values()
                .any(|waiting| matches!(waiting, Waiting::Url { .. }))
    }

    pub(super) fn complete(&mut self, elicitation_id: &str) -> Option<LinkComplete> {
        let waiting = self.waiting.iter().find_map(|(id, waiting)| {
            matches!(waiting, Waiting::Url { elicitation_id: known, .. } if known == elicitation_id)
                .then_some(*id)
        });
        if let Some(id) = waiting {
            let waiting = self.waiting.remove(&id)?;
            let child = waiting.owner().is_some();
            let kind = waiting.answer_cancelled();
            return Some(LinkComplete::Withdrawn(Box::new(withdrawn(
                id, child, kind,
            ))));
        }
        if self.accepted_urls.remove(elicitation_id) {
            return Some(LinkComplete::Completed);
        }
        None
    }

    pub(super) fn plan(&mut self, plan: String) -> ToolAsk {
        let ask = self.next;
        self.next += 1;
        withdrawn(ask, false, AskKind::Plan { plan })
    }

    pub(super) fn answer(&mut self, ask: &ToolAsk, answer: &AskAnswer) -> AnswerOutcome {
        let Responder::Acp { ask: id, .. } = ask.responder else {
            return AnswerOutcome::Done(ask.kind.outcome(AskVerdict::Cancelled));
        };
        let Some(waiting) = self.waiting.remove(&id) else {
            debug!(
                ask = id,
                "an answer came for an ACP ask that is no longer open"
            );
            return AnswerOutcome::Done(ask.kind.outcome(AskVerdict::Cancelled));
        };
        match waiting {
            Waiting::Permission { kind, reply, .. } => {
                let reply_outcome = outcome(&kind, answer);
                let verdict = permission_verdict(&kind, &reply_outcome);
                reply.reply(&RequestPermissionResponse::new(reply_outcome));
                AnswerOutcome::Done(kind.outcome(verdict))
            }
            Waiting::Pick {
                pick,
                kind,
                reply,
                request_id,
                owner,
            } => match pick.picked(answer) {
                Ok(Some(id)) => {
                    reply.reply(&selected_permission(id));
                    AnswerOutcome::Done(kind.outcome(AskVerdict::Answered))
                }
                Ok(None) => {
                    reply.reply(&cancelled_permission());
                    AnswerOutcome::Done(kind.outcome(AskVerdict::Cancelled))
                }
                Err(NotOffered) => {
                    let kind = pick.reasked();
                    let child = owner.is_some();
                    self.waiting.insert(
                        id,
                        Waiting::Pick {
                            pick,
                            kind: kind.clone(),
                            reply,
                            request_id,
                            owner,
                        },
                    );
                    AnswerOutcome::Invalid(Box::new(withdrawn(id, child, kind)))
                }
            },
            Waiting::Url {
                elicitation_id,
                kind,
                reply,
                ..
            } => {
                let response = match answer {
                    AskAnswer::Allow => {
                        self.accepted_urls.insert(elicitation_id);
                        accepted_without_content()
                    }
                    AskAnswer::Deny { .. } => crate::harness::acp::elicitation::declined(),
                    _ => cancelled(),
                };
                let verdict = elicitation_verdict(&response);
                reply.reply(&response);
                AnswerOutcome::Done(kind.outcome(verdict))
            }
            Waiting::Elicitation {
                form,
                kind,
                reply,
                owner,
                request_id,
            } => match form.answer(answer) {
                Ok(response) => {
                    let verdict = elicitation_verdict(&response);
                    reply.reply(&response);
                    AnswerOutcome::Done(kind.outcome(verdict))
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

    fn withdraw(
        &mut self,
        keep: impl Fn(Option<&agent_client_protocol_schema::v1::SessionId>) -> bool,
    ) -> Vec<ToolAsk> {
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

    pub(super) fn cancel_child(
        &mut self,
        child: &agent_client_protocol_schema::v1::SessionId,
    ) -> Vec<ToolAsk> {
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
        RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(
            wire_permission_option_id(&AcpPermissionOptionId(id.to_owned())),
        ))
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
