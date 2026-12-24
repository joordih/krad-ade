use agent_client_protocol_schema::v1::CancelRequestNotification;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tracing::debug;

use super::{AcpError, Outgoing};
use crate::harness::acp::methods;
use crate::harness::acp::rpc::{ErrorCode, OutgoingNotification, RpcError};
use crate::live::control::json_line;

pub(super) type Answer = Result<Value, RpcError>;

#[derive(Debug)]
pub(crate) enum Waited<R> {
    Waiting,
    Answered(Result<R, AcpError>),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SessionState {
    #[default]
    Unopened,
    Loading,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OpeningKind {
    New,
    Load,
    Resume,
    Fork,
}

impl OpeningKind {
    const fn state(self) -> SessionState {
        match self {
            Self::Load | Self::Resume => SessionState::Loading,
            Self::New | Self::Fork => SessionState::Unopened,
        }
    }

    const fn replays(self) -> bool {
        matches!(self, Self::Load)
    }
}

#[derive(Clone, Copy, Debug)]
struct Opening {
    id: u64,
    before: SessionState,
    kind: OpeningKind,
}

#[derive(Debug)]
pub(super) struct Settled {
    pub(super) waiter: Option<SyncSender<Answer>>,
    pub(super) replay_ended: bool,
}

#[derive(Debug, Default)]
pub(super) struct Waiters {
    closed: bool,
    waiting: HashMap<u64, SyncSender<Answer>>,
    session: SessionState,
    opening: Option<Opening>,
}

impl Waiters {
    pub(super) fn wait_for(&mut self, id: u64, answered: SyncSender<Answer>) -> bool {
        if self.closed {
            return false;
        }
        self.waiting.insert(id, answered);
        true
    }

    pub(super) fn opens_session(&mut self, id: u64, kind: OpeningKind) {
        self.opening = Some(Opening {
            id,
            before: self.session,
            kind,
        });
        self.session = kind.state();
    }

    pub(super) const fn session(&self) -> SessionState {
        self.session
    }

    pub(super) fn forget(&mut self, id: u64) -> bool {
        let pending = self.waiting.remove(&id).is_some();
        if let Some(opening) = self.opening.take_if(|opening| opening.id == id) {
            self.session = opening.before;
        }
        pending
    }

    pub(super) fn settle(&mut self, id: u64, answer: &Answer) -> Settled {
        let mut replay_ended = false;
        if let Some(opening) = self.opening.take_if(|opening| opening.id == id) {
            if answer.is_ok() {
                self.session = SessionState::Open;
                replay_ended = opening.kind.replays();
            } else {
                self.session = opening.before;
            }
        }
        Settled {
            waiter: self.waiting.remove(&id),
            replay_ended,
        }
    }

    pub(super) fn close(&mut self) {
        self.closed = true;
        self.waiting.clear();
    }

    pub(super) const fn is_closed(&self) -> bool {
        self.closed
    }
}

#[must_use]
#[derive(Debug)]
pub struct Pending<R> {
    id: u64,
    answer: Receiver<Answer>,
    waiters: Arc<Mutex<Waiters>>,
    outbox: SyncSender<Outgoing>,
    answer_type: PhantomData<fn() -> R>,
}

impl<R> Pending<R> {
    pub(super) const fn new(
        id: u64,
        answer: Receiver<Answer>,
        waiters: Arc<Mutex<Waiters>>,
        outbox: SyncSender<Outgoing>,
    ) -> Self {
        Self {
            id,
            answer,
            waiters,
            outbox,
            answer_type: PhantomData,
        }
    }

    fn cancel_request(&self) {
        let Ok(number) = i64::try_from(self.id) else {
            return;
        };
        let notification = CancelRequestNotification::new(number);
        let line = json_line(&OutgoingNotification::new(
            methods::CANCEL_REQUEST,
            &notification,
        ));
        if self.outbox.try_send(Outgoing::Line(line)).is_err() {
            debug!("the ACP agent is gone or full before a cancel request");
        }
    }
}

impl<R: DeserializeOwned> Pending<R> {
    pub(crate) fn poll(&self, timeout: Duration) -> Waited<R> {
        match self.answer.recv_timeout(timeout) {
            Ok(answer) => Waited::Answered(read_answer(answer)),
            Err(RecvTimeoutError::Timeout) => Waited::Waiting,
            Err(RecvTimeoutError::Disconnected) => Waited::Answered(Err(AcpError::Gone)),
        }
    }

    /// # Errors
    ///
    /// Returns [`AcpError::Refused`] when the agent answers with an error, [`AcpError::Gone`] when
    /// its output ends first and [`AcpError::Shape`] when the answer does not read as `R`.
    pub fn wait(self) -> Result<R, AcpError> {
        let answer = self.answer.recv().map_err(|_| AcpError::Gone)?;
        read_answer(answer)
    }

    /// # Errors
    ///
    /// As [`Pending::wait`], and [`AcpError::Timeout`] when no answer comes within `timeout`.
    pub fn wait_timeout(self, timeout: Duration) -> Result<R, AcpError> {
        let answer = self
            .answer
            .recv_timeout(timeout)
            .map_err(|error| match error {
                RecvTimeoutError::Timeout => AcpError::Timeout,
                RecvTimeoutError::Disconnected => AcpError::Gone,
            })?;
        read_answer(answer)
    }
}

impl<R> Drop for Pending<R> {
    fn drop(&mut self) {
        let pending = self
            .waiters
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .forget(self.id);
        if pending {
            self.cancel_request();
        }
    }
}

fn read_answer<R: DeserializeOwned>(answer: Answer) -> Result<R, AcpError> {
    let value = match answer {
        Ok(value) => value,
        Err(error) if error.code == ErrorCode::REQUEST_CANCELLED => {
            return Err(AcpError::Cancelled);
        }
        Err(error) => return Err(AcpError::Refused(error)),
    };
    Ok(serde_json::from_value(value)?)
}
