mod pending;
mod responder;
mod router;

use agent_client_protocol_schema::v1::{
    AuthStatusRequest, AuthStatusResponse, AuthStatusUpdateNotification, AuthenticateRequest,
    AuthenticateResponse, CancelNotification, CancelRequestNotification, CloseSessionRequest,
    CloseSessionResponse, CompleteElicitationNotification, DeleteSessionRequest,
    DeleteSessionResponse, InitializeRequest, ListSessionsRequest, LoadSessionRequest,
    LogoutRequest, LogoutResponse, NewSessionRequest, PromptRequest, SessionNotification,
    SessionOptionsRequest, SessionOptionsResponse, SetSessionConfigOptionRequest,
    SetSessionModeRequest, SetSessionModeResponse, SetSessionTitleRequest, SetSessionTitleResponse,
};
use serde::Serialize;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use thiserror::Error;
use tracing::debug;

pub(crate) use pending::Waited;
pub use pending::{Pending, SessionState};
pub use responder::{AgentRequest, Responder};

use super::methods;
use super::prompt::PromptResponse;
use super::rpc::{EmptyResponse, OutgoingNotification, OutgoingRequest, RpcError};
use super::setup::{
    ForkSessionRequest, InitializeResponse, ListSessionsResponse, LoadSessionResponse,
    NewSessionResponse, SetConfigOptionResponse, SetSessionModelRequest,
};
use crate::live::control::json_line;
use crate::transport::cloud::HarnessLines;
use pending::{OpeningKind, Waiters};
use router::Router;

const OUTBOX_CAPACITY: usize = 64;
const FLUSH_POLL: Duration = Duration::from_millis(5);

pub(super) enum Outgoing {
    Line(String),
    Flush(SyncSender<()>),
}

#[derive(Debug, Error)]
pub enum AcpError {
    #[error("the agent refused the request: {0}")]
    Refused(RpcError),
    #[error("the agent stopped answering")]
    Gone,
    #[error("the agent did not answer in time")]
    Timeout,
    #[error("the request was cancelled")]
    Cancelled,
    #[error("the agent sent an answer the app cannot read: {0}")]
    Shape(#[from] serde_json::Error),
}

pub trait AcpClient: Send + 'static {
    fn session_update(&mut self, notification: SessionNotification);
    fn request(&mut self, request: AgentRequest, session: SessionState);
    fn cancel_request(&mut self, notification: CancelRequestNotification);
    fn auth_status_update(&mut self, status: AuthStatusUpdateNotification);
    fn elicitation_completed(&mut self, notification: CompleteElicitationNotification);
    fn replay_ended(&mut self);
    fn closed(&mut self);
}

pub struct AcpConnection {
    outbox: SyncSender<Outgoing>,
    waiters: Arc<Mutex<Waiters>>,
    next_id: AtomicU64,
}

impl AcpConnection {
    #[cfg(test)]
    pub fn start<R, W, C>(input: R, output: W, client: C) -> Self
    where
        R: Read + Send + 'static,
        W: Write + Send + 'static,
        C: AcpClient,
    {
        Self::start_lines(HarnessLines::plain(input), output, client)
    }

    #[tracing::instrument(skip_all)]
    pub(crate) fn start_lines<R, W, C>(input: HarnessLines<R>, output: W, client: C) -> Self
    where
        R: Read + Send + 'static,
        W: Write + Send + 'static,
        C: AcpClient,
    {
        let (outbox, lines) = sync_channel::<Outgoing>(OUTBOX_CAPACITY);
        let waiters = Arc::new(Mutex::new(Waiters::default()));
        thread::spawn(move || write_lines(output, &lines));
        let router = Router::new(Arc::clone(&waiters), outbox.clone(), client);
        thread::spawn(move || router.read(input));
        Self {
            outbox,
            waiters,
            next_id: AtomicU64::new(0),
        }
    }

    pub fn initialize(&self, request: &InitializeRequest) -> Pending<InitializeResponse> {
        self.call(methods::INITIALIZE, request)
    }

    pub fn authenticate(&self, request: &AuthenticateRequest) -> Pending<AuthenticateResponse> {
        self.call(methods::AUTHENTICATE, request)
    }

    pub fn auth_status(&self) -> Pending<AuthStatusResponse> {
        self.call(methods::AUTH_STATUS, &AuthStatusRequest::new())
    }

    pub fn logout(&self) -> Pending<LogoutResponse> {
        self.call(methods::LOGOUT, &LogoutRequest::new())
    }

    pub fn new_session(&self, request: &NewSessionRequest) -> Pending<NewSessionResponse> {
        self.open_session(methods::SESSION_NEW, request, OpeningKind::New)
    }

    pub fn load_session(&self, request: &LoadSessionRequest) -> Pending<LoadSessionResponse> {
        self.open_session(methods::SESSION_LOAD, request, OpeningKind::Load)
    }

    pub fn resume_session(&self, request: &LoadSessionRequest) -> Pending<LoadSessionResponse> {
        self.open_session(methods::SESSION_RESUME, request, OpeningKind::Resume)
    }

    pub fn fork_session(&self, request: &ForkSessionRequest) -> Pending<NewSessionResponse> {
        self.open_session(methods::SESSION_FORK, request, OpeningKind::Fork)
    }

    pub fn prompt(&self, request: &PromptRequest) -> Pending<PromptResponse> {
        self.call(methods::SESSION_PROMPT, request)
    }

    pub fn set_mode(&self, request: &SetSessionModeRequest) -> Pending<SetSessionModeResponse> {
        self.call(methods::SESSION_SET_MODE, request)
    }

    pub fn set_model(&self, request: &SetSessionModelRequest) -> Pending<EmptyResponse> {
        self.call(methods::SESSION_SET_MODEL, request)
    }

    pub fn set_config_option(
        &self,
        request: &SetSessionConfigOptionRequest,
    ) -> Pending<SetConfigOptionResponse> {
        self.call(methods::SESSION_SET_CONFIG_OPTION, request)
    }

    pub fn close_session(&self, request: &CloseSessionRequest) -> Pending<CloseSessionResponse> {
        self.call(methods::SESSION_CLOSE, request)
    }

    pub fn list_sessions(&self, request: &ListSessionsRequest) -> Pending<ListSessionsResponse> {
        self.call(methods::SESSION_LIST, request)
    }

    pub fn delete_session(&self, request: &DeleteSessionRequest) -> Pending<DeleteSessionResponse> {
        self.call(methods::SESSION_DELETE, request)
    }

    pub fn set_title(&self, request: &SetSessionTitleRequest) -> Pending<SetSessionTitleResponse> {
        self.call(methods::SESSION_SET_TITLE, request)
    }

    pub fn options(&self, request: &SessionOptionsRequest) -> Pending<SessionOptionsResponse> {
        self.call(methods::SESSION_OPTIONS, request)
    }

    pub(crate) fn flush(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let (done, flushed) = sync_channel(1);
        let mut marker = Outgoing::Flush(done);
        loop {
            match self.outbox.try_send(marker) {
                Ok(()) => break,
                Err(TrySendError::Disconnected(_)) => return false,
                Err(TrySendError::Full(returned)) => {
                    marker = returned;
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return false;
                    }
                    thread::sleep(left.min(FLUSH_POLL));
                }
            }
        }
        let left = deadline.saturating_duration_since(Instant::now());
        flushed.recv_timeout(left).is_ok()
    }

    pub(crate) fn is_gone(&self) -> bool {
        self.waiters
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_closed()
    }

    pub fn cancel(&self, notification: &CancelNotification) {
        let line = json_line(&OutgoingNotification::new(
            methods::SESSION_CANCEL,
            notification,
        ));
        if self.outbox.send(Outgoing::Line(line)).is_err() {
            debug!("the ACP agent is gone before a cancel");
        }
    }

    fn call<P: Serialize, R>(&self, method: &'static str, params: &P) -> Pending<R> {
        self.call_as(self.next_id(), method, params)
    }

    fn open_session<P: Serialize, R>(
        &self,
        method: &'static str,
        params: &P,
        kind: OpeningKind,
    ) -> Pending<R> {
        let id = self.next_id();
        self.waiters
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .opens_session(id, kind);
        self.call_as(id, method, params)
    }

    fn next_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    fn call_as<P: Serialize, R>(&self, id: u64, method: &'static str, params: &P) -> Pending<R> {
        let (answered, answer) = sync_channel(1);
        let open = self
            .waiters
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .wait_for(id, answered);
        let pending = Pending::new(id, answer, Arc::clone(&self.waiters), self.outbox.clone());
        if !open {
            debug!(method, "the ACP agent is gone before a request");
            return pending;
        }
        let line = json_line(&OutgoingRequest::new(id, method, params));
        if self.outbox.send(Outgoing::Line(line)).is_err() {
            debug!(method, "the ACP agent stopped reading before a request");
            self.waiters
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .forget(id);
        }
        pending
    }
}

fn write_lines(mut output: impl Write, lines: &Receiver<Outgoing>) {
    while let Ok(outgoing) = lines.recv() {
        match outgoing {
            Outgoing::Line(line) => {
                if let Err(error) = output
                    .write_all(line.as_bytes())
                    .and_then(|()| output.flush())
                {
                    debug!(%error, "the ACP agent stopped reading");
                    break;
                }
            }
            Outgoing::Flush(done) => {
                if output.flush().is_err() {
                    break;
                }
                if done.send(()).is_err() {
                    debug!("a flushed ACP chat stopped waiting for its writer");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
