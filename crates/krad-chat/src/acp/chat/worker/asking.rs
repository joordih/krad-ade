use tracing::debug;

use super::{Flow, Worker};
use crate::acp::chat::asks::Form;
use crate::acp::chat::trusted::trusted_answer;
use crate::acp::connection::AgentRequest;
use crate::acp::elicitation::{CreateElicitationResponse, ElicitationScope};
use crate::acp::permission::{RequestPermissionOutcome, RequestPermissionResponse};
use crate::control::LiveEvent;

impl<S: FnMut(LiveEvent)> Worker<S> {
    pub(super) fn asked(&mut self, request: AgentRequest) -> Flow {
        match request {
            AgentRequest::Elicitation(request, reply) => {
                let mine = matches!(
                    &request.scope,
                    ElicitationScope::Session(scope)
                        if self.session.as_ref() == Some(&scope.session_id)
                );
                if !mine {
                    debug!("declined an elicitation for another session");
                    reply.reply(&CreateElicitationResponse::Cancel);
                    return Flow::Go;
                }
                let Some(form) = Form::from_request(&request) else {
                    debug!("declined an elicitation whose form cannot be shown");
                    reply.reply(&CreateElicitationResponse::Cancel);
                    return Flow::Go;
                };
                let ask = self.asks.questioned(form, reply);
                (self.sink)(LiveEvent::Ask(Box::new(ask)));
            }
            request => {
                if let Some((asked, reply)) = self.client_side.serve(request) {
                    let trusted =
                        trusted_answer(&asked.tool_call, &asked.options, &self.launch.trusted);
                    if let Some(option_id) = trusted {
                        reply.reply(&RequestPermissionResponse {
                            outcome: RequestPermissionOutcome::Selected { option_id },
                        });
                        return Flow::Go;
                    }
                    let tool = self.translator.asked_tool(&asked.tool_call);
                    self.watch_new_terminals();
                    let ask = self.asks.asked(tool, asked.options, reply);
                    (self.sink)(LiveEvent::Ask(Box::new(ask)));
                }
            }
        }
        Flow::Go
    }
}
