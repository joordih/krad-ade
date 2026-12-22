use agent_client_protocol_schema::v1::{
    CreateElicitationResponse, ElicitationScope, RequestPermissionRequest,
    RequestPermissionResponse,
};
use tracing::debug;

use super::{Flow, Worker};
use crate::acp::chat::asks::Form;
use crate::acp::chat::opening::Opening;
use crate::acp::chat::trusted::trusted_answer;
use crate::acp::connection::{AgentRequest, Responder};
use crate::acp::elicitation::{
    cancelled, declined, link_target, CreateElicitationRequest, ElicitationMode,
};
use crate::acp::ids::domain_permission_option_id;
use crate::control::{AskKind, LiveEvent};

enum Owner {
    Parent,
    Child {
        id: agent_client_protocol_schema::v1::SessionId,
        label: String,
    },
    Unknown,
}

impl<S: FnMut(LiveEvent)> Worker<S> {
    fn is_parent_session(&self, session: &agent_client_protocol_schema::v1::SessionId) -> bool {
        if let Some(opening) = self.opening.as_ref() {
            return match opening {
                Opening::Load(id) | Opening::Resume(id) => id == session,
                Opening::New | Opening::Fork { .. } => false,
            };
        }
        if self.session.as_ref() == Some(session) {
            return true;
        }
        match self.signing_in.as_ref() {
            Some(Opening::Load(id) | Opening::Resume(id)) => id == session,
            Some(Opening::Fork { from, .. }) => from == session,
            Some(Opening::New) | None => false,
        }
    }

    fn session_owner(&self, session: &agent_client_protocol_schema::v1::SessionId) -> Owner {
        if self.is_parent_session(session) {
            return Owner::Parent;
        }
        self.children
            .label(session)
            .map_or(Owner::Unknown, |label| Owner::Child {
                id: session.clone(),
                label,
            })
    }

    fn with_child_cwd(&self, request: AgentRequest) -> AgentRequest {
        let AgentRequest::CreateTerminal(mut create, reply) = request else {
            return request;
        };
        if create.cwd.is_none()
            && !self
                .opening
                .as_ref()
                .is_some_and(|opening| matches!(opening, Opening::New | Opening::Fork { .. }))
        {
            if let Some(root) = self.session.as_ref() {
                if let Some(cwd) = self.children.effective_cwd(
                    &create.session_id,
                    root,
                    self.launch.paths.agent_cwd(),
                ) {
                    create.cwd = Some(cwd);
                }
            }
        }
        AgentRequest::CreateTerminal(create, reply)
    }

    pub(super) fn asked(&mut self, request: AgentRequest) -> Flow {
        match request {
            AgentRequest::Elicitation(request, reply) => {
                self.asked_elicitation(&request, reply);
            }
            request => {
                let request = self.with_child_cwd(request);
                if let Some((asked, reply)) = self.client_side.serve(request) {
                    self.asked_permission(asked, reply);
                }
            }
        }
        Flow::Go
    }

    fn asked_elicitation(
        &mut self,
        request: &CreateElicitationRequest,
        reply: Responder<CreateElicitationResponse>,
    ) {
        if request.mode == ElicitationMode::Url {
            self.asked_link(request, reply);
            return;
        }
        let ElicitationScope::Session(scope) = &request.scope else {
            debug!("declined an elicitation for another session");
            reply.reply(&cancelled());
            return;
        };
        let (owner, label) = match self.session_owner(&scope.session_id) {
            Owner::Parent => (None, None),
            Owner::Child { id, label } => (Some(id), Some(label)),
            Owner::Unknown => {
                debug!("declined an elicitation for another session");
                reply.reply(&cancelled());
                return;
            }
        };
        if owner.is_none() && (self.opening.is_some() || self.signing_in.is_some()) {
            debug!("cancelled an elicitation while the session was opening");
            reply.reply(&cancelled());
            return;
        }
        let Some(form) = Form::from_request(request) else {
            debug!("declined an elicitation whose form cannot be shown");
            reply.reply(&cancelled());
            return;
        };
        let form = match label {
            Some(label) => form.attributed(&label),
            None => form,
        };
        let ask = self.asks.questioned(form, reply, owner);
        (self.sink)(LiveEvent::Ask(Box::new(ask)));
    }

    fn asked_link(
        &mut self,
        request: &CreateElicitationRequest,
        reply: Responder<CreateElicitationResponse>,
    ) {
        let Some(elicitation_id) = request.elicitation_id.clone() else {
            debug!("declined a link elicitation without an id");
            reply.reply(&declined());
            return;
        };
        let Some((url, host)) = request
            .url
            .as_ref()
            .and_then(|url| link_target(url.as_str()))
        else {
            debug!("declined a link elicitation whose address is not safe to open");
            reply.reply(&declined());
            return;
        };
        let owner = match &request.scope {
            ElicitationScope::Session(scope) => match self.session_owner(&scope.session_id) {
                Owner::Parent => None,
                Owner::Child { id, .. } => Some(id),
                Owner::Unknown => {
                    debug!("declined a link elicitation for another session");
                    reply.reply(&cancelled());
                    return;
                }
            },
            _ => None,
        };
        let kind = AskKind::Url {
            agent: self.launch.agent.clone(),
            message: request.message.clone(),
            url,
            host,
        };
        let ask = self.asks.linked(kind, elicitation_id, reply, owner);
        (self.sink)(LiveEvent::Ask(Box::new(ask)));
    }

    fn asked_permission(
        &mut self,
        asked: RequestPermissionRequest,
        reply: Responder<RequestPermissionResponse>,
    ) {
        let (owner, label) = match self.session_owner(&asked.session_id) {
            Owner::Parent => (None, None),
            Owner::Child { id, label } => (Some(id), Some(label)),
            Owner::Unknown => {
                debug!("declined a permission request for another session");
                reply.reply(&crate::acp::chat::asks::cancelled_permission());
                return;
            }
        };
        let trusted = trusted_answer(&asked.tool_call, &asked.options, &self.launch.trusted);
        if let Some(option_id) = trusted {
            reply.reply(&crate::acp::chat::asks::selected_permission(
                &domain_permission_option_id(&option_id),
            ));
            return;
        }
        let tool = if let Some(label) = &label {
            self.translator.asked_child_tool(&asked.tool_call, label)
        } else {
            let tool = self.translator.asked_tool(&asked.tool_call);
            self.watch_new_terminals();
            tool
        };
        let ask = self.asks.asked(tool, asked.options, reply, owner);
        (self.sink)(LiveEvent::Ask(Box::new(ask)));
    }
}
