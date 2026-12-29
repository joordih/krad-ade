use agent_client_protocol_schema::v1::{
    AuthStatusUpdateNotification, CancelRequestNotification, CompleteElicitationNotification,
    CreateTerminalRequest,
};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::Value;
use std::io::Read;
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex, PoisonError};
use tracing::{debug, trace};

use super::pending::{Answer, SessionState, Waiters};
use super::responder::{AgentRequest, ReplyTo};
use super::AcpClient;
use super::Outgoing;
use crate::harness::acp::elicitation::CreateElicitationRequest;
use crate::harness::acp::lenient::{clean_config_options, read_notification};
use crate::harness::acp::methods;
use crate::harness::acp::rpc::{ErrorCode, Incoming, RequestId, RpcError};
use crate::harness::acp::secrets::Redacted;
use crate::transport::cloud::{HarnessLines, LineOrigin};

const UPDATE_KIND_POINTER: &str = "/update/sessionUpdate";
const UNKNOWN_METHOD_TEXT: &str = "Krad ADE does not handle this method";

#[derive(Deserialize)]
struct ElicitationEnvelope {
    params: CreateElicitationRequest,
}

pub(super) struct Router<C> {
    waiters: Arc<Mutex<Waiters>>,
    outbox: SyncSender<Outgoing>,
    client: C,
}

impl<C: AcpClient> Router<C> {
    pub(super) const fn new(
        waiters: Arc<Mutex<Waiters>>,
        outbox: SyncSender<Outgoing>,
        client: C,
    ) -> Self {
        Self {
            waiters,
            outbox,
            client,
        }
    }

    pub(super) fn read(mut self, input: HarnessLines<impl Read>) {
        for line in input {
            match line {
                Ok(line) => self.route(&line.text, line.origin),
                Err(error) => {
                    debug!(%error, "the ACP agent output ended with an error");
                    break;
                }
            }
        }
        self.waiters
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .close();
        self.client.closed();
    }

    fn route(&mut self, line: &str, origin: LineOrigin) {
        let line = line.trim();
        if line.is_empty() {
            return;
        }
        let incoming = match serde_json::from_str::<Incoming>(line) {
            Ok(incoming) => incoming,
            Err(error) => {
                debug!(category = ?error.classify(), "skipped a line from the ACP agent that is not JSON-RPC");
                return;
            }
        };
        if origin.is_replayed() && !matches!(incoming, Incoming::Request { .. }) {
            trace!("skipped a replayed ACP message that is not a request");
            return;
        }
        match incoming {
            Incoming::Success { id, mut result } => {
                clean_config_options(&mut result);
                self.settle(&id, Ok(result));
            }
            Incoming::Failure { id, error } => self.settle(&id, Err(error)),
            Incoming::Notification { method, params } => self.notified(&method, params),
            Incoming::Request { id, method, .. } if method == methods::ELICITATION_CREATE => {
                self.requested_elicitation(id, line);
            }
            Incoming::Request { id, method, params } => self.requested(id, &method, params),
        }
    }

    fn settle(&mut self, id: &RequestId, answer: Answer) {
        let RequestId::Number(number) = id else {
            debug!(
                ?id,
                "skipped an ACP answer to a request the app did not send"
            );
            return;
        };
        let settled = u64::try_from(*number).ok().map(|number| {
            self.waiters
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .settle(number, &answer)
        });
        let Some(settled) = settled else {
            debug!(?id, "skipped an ACP answer nobody waits for");
            return;
        };
        if let Some(waiter) = settled.waiter {
            if waiter.send(answer).is_err() {
                debug!(?id, "an ACP answer came after its caller left");
            }
        } else {
            debug!(?id, "skipped an ACP answer nobody waits for");
        }
        if settled.replay_ended {
            self.client.replay_ended();
        }
    }

    fn notified(&mut self, method: &str, params: Value) {
        if method == methods::CANCEL_REQUEST {
            match serde_json::from_value::<CancelRequestNotification>(params) {
                Ok(notification) => self.client.cancel_request(notification),
                Err(error) => debug!(
                    category = ?error.classify(),
                    "skipped an ACP cancel request the app cannot read"
                ),
            }
            return;
        }
        if method == methods::AUTH_STATUS_UPDATE {
            match serde_json::from_value::<AuthStatusUpdateNotification>(params) {
                Ok(notification) => self.client.auth_status_update(notification),
                Err(error) => debug!(
                    category = ?error.classify(),
                    "skipped an ACP auth status update the app cannot read"
                ),
            }
            return;
        }
        if method == methods::ELICITATION_COMPLETE {
            match serde_json::from_value::<CompleteElicitationNotification>(params) {
                Ok(notification) => self.client.elicitation_completed(notification),
                Err(error) => debug!(
                    category = ?error.classify(),
                    "skipped an ACP elicitation completion the app cannot read"
                ),
            }
            return;
        }
        if method != methods::SESSION_UPDATE {
            debug!(
                method,
                "skipped an ACP notification the app does not handle"
            );
            return;
        }
        let kind = params
            .pointer(UPDATE_KIND_POINTER)
            .and_then(Value::as_str)
            .map(str::to_owned);
        match read_notification(params) {
            Ok(notification) => {
                trace!(?kind, "ACP session update");
                self.client.session_update(notification);
            }
            Err(error) => debug!(
                ?kind,
                category = ?error.classify(),
                "skipped an ACP session update the app cannot read"
            ),
        }
    }

    fn session(&self) -> SessionState {
        self.waiters
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .session()
    }

    fn requested(&mut self, id: RequestId, method: &str, params: Value) {
        let reply_to = ReplyTo::new(id, self.outbox.clone());
        match read_request(method, params, &reply_to) {
            Ok(request) => {
                let session = self.session();
                self.client.request(request, session);
            }
            Err(error) => {
                debug!(method, code = error.code.0, "refused an ACP request");
                reply_to.send_error(&error);
            }
        }
    }

    fn requested_elicitation(&mut self, id: RequestId, line: &str) {
        let reply_to = ReplyTo::new(id, self.outbox.clone());
        match serde_json::from_str::<ElicitationEnvelope>(line) {
            Ok(ElicitationEnvelope { params }) => {
                let session = self.session();
                self.client.request(
                    AgentRequest::Elicitation(params, reply_to.responder()),
                    session,
                );
            }
            Err(error) => {
                debug!(code = ErrorCode::INVALID_PARAMS.0, "refused an ACP request");
                reply_to.send_error(&RpcError::new(ErrorCode::INVALID_PARAMS, error.to_string()));
            }
        }
    }
}

fn read_request(method: &str, params: Value, reply_to: &ReplyTo) -> Result<AgentRequest, RpcError> {
    Ok(match method {
        methods::SESSION_REQUEST_PERMISSION => {
            AgentRequest::RequestPermission(Box::new(read_params(params)?), reply_to.responder())
        }
        methods::FS_READ_TEXT_FILE => {
            AgentRequest::ReadTextFile(read_params(params)?, reply_to.responder())
        }
        methods::FS_WRITE_TEXT_FILE => {
            AgentRequest::WriteTextFile(read_params(params)?, reply_to.responder())
        }
        methods::TERMINAL_CREATE => AgentRequest::CreateTerminal(
            Redacted::new(read_params::<CreateTerminalRequest>(params)?),
            reply_to.responder(),
        ),
        methods::TERMINAL_OUTPUT => {
            AgentRequest::TerminalOutput(read_params(params)?, reply_to.responder())
        }
        methods::TERMINAL_WAIT_FOR_EXIT => {
            AgentRequest::WaitForTerminalExit(read_params(params)?, reply_to.responder())
        }
        methods::TERMINAL_KILL => {
            AgentRequest::KillTerminal(read_params(params)?, reply_to.responder())
        }
        methods::TERMINAL_RELEASE => {
            AgentRequest::ReleaseTerminal(read_params(params)?, reply_to.responder())
        }
        _ => {
            return Err(RpcError::new(
                ErrorCode::METHOD_NOT_FOUND,
                UNKNOWN_METHOD_TEXT,
            ))
        }
    })
}

fn read_params<P: DeserializeOwned>(params: Value) -> Result<P, RpcError> {
    serde_json::from_value(params)
        .map_err(|error| RpcError::new(ErrorCode::INVALID_PARAMS, error.to_string()))
}
