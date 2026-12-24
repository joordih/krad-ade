use agent_client_protocol_schema::v1::{
    CreateElicitationResponse, CreateTerminalRequest, CreateTerminalResponse, KillTerminalRequest,
    KillTerminalResponse, ReadTextFileRequest, ReadTextFileResponse, ReleaseTerminalRequest,
    ReleaseTerminalResponse, RequestPermissionRequest, RequestPermissionResponse,
    TerminalOutputRequest, TerminalOutputResponse, WaitForTerminalExitRequest,
    WaitForTerminalExitResponse, WriteTextFileRequest, WriteTextFileResponse,
};
use serde::Serialize;
use std::marker::PhantomData;
use std::sync::mpsc::SyncSender;
use tracing::debug;

use super::Outgoing;
use crate::harness::acp::elicitation::CreateElicitationRequest;
use crate::harness::acp::rpc::{ErrorCode, OutgoingError, OutgoingResult, RequestId, RpcError};
use crate::harness::acp::secrets::Redacted;
use crate::live::control::json_line;

const UNANSWERED_TEXT: &str = "the client dropped the request without answering";

#[derive(Debug)]
pub enum AgentRequest {
    RequestPermission(
        Box<RequestPermissionRequest>,
        Responder<RequestPermissionResponse>,
    ),
    ReadTextFile(ReadTextFileRequest, Responder<ReadTextFileResponse>),
    WriteTextFile(WriteTextFileRequest, Responder<WriteTextFileResponse>),
    CreateTerminal(
        Redacted<CreateTerminalRequest>,
        Responder<CreateTerminalResponse>,
    ),
    TerminalOutput(TerminalOutputRequest, Responder<TerminalOutputResponse>),
    WaitForTerminalExit(
        WaitForTerminalExitRequest,
        Responder<WaitForTerminalExitResponse>,
    ),
    KillTerminal(KillTerminalRequest, Responder<KillTerminalResponse>),
    ReleaseTerminal(ReleaseTerminalRequest, Responder<ReleaseTerminalResponse>),
    Elicitation(
        CreateElicitationRequest,
        Responder<CreateElicitationResponse>,
    ),
}

#[derive(Clone, Debug)]
pub(super) struct ReplyTo {
    id: RequestId,
    outbox: SyncSender<Outgoing>,
}

impl ReplyTo {
    pub(super) const fn new(id: RequestId, outbox: SyncSender<Outgoing>) -> Self {
        Self { id, outbox }
    }

    pub(super) fn responder<R>(&self) -> Responder<R> {
        Responder {
            reply_to: Some(self.clone()),
            answer_type: PhantomData,
        }
    }

    fn send_result(&self, result: &impl Serialize) {
        self.send(json_line(&OutgoingResult::new(&self.id, result)));
    }

    pub(super) fn send_error(&self, error: &RpcError) {
        self.send(json_line(&OutgoingError::new(&self.id, error)));
    }

    fn send(&self, line: String) {
        if self.outbox.send(Outgoing::Line(line)).is_err() {
            debug!(id = ?self.id, "the ACP agent is gone before an answer");
        }
    }
}

#[must_use]
#[derive(Debug)]
pub struct Responder<R> {
    reply_to: Option<ReplyTo>,
    answer_type: PhantomData<fn(R)>,
}

impl<R: Serialize> Responder<R> {
    pub fn reply(mut self, result: &R) {
        if let Some(reply_to) = self.reply_to.take() {
            reply_to.send_result(result);
        }
    }
}

impl<R> Responder<R> {
    #[must_use]
    pub fn request_id(&self) -> Option<&RequestId> {
        self.reply_to.as_ref().map(|reply_to| &reply_to.id)
    }

    pub fn fail(mut self, error: &RpcError) {
        if let Some(reply_to) = self.reply_to.take() {
            reply_to.send_error(error);
        }
    }
}

impl<R> Drop for Responder<R> {
    fn drop(&mut self) {
        if let Some(reply_to) = self.reply_to.take() {
            reply_to.send_error(&RpcError::new(ErrorCode::INTERNAL_ERROR, UNANSWERED_TEXT));
        }
    }
}
