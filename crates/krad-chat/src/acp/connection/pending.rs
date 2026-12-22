use serde::de::DeserializeOwned;
use serde_json::Value;
use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tracing::debug;

use super::{AcpError, Outgoing};
use crate::acp::cancel::CancelRequestNotification;
use crate::acp::methods;
use crate::acp::rpc::{ErrorCode, OutgoingNotification, RequestId, RpcError};
use crate::control::json_line;

pub(super) type Answer = Result<Value, RpcError>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SessionState {
    #[default]
    Unopened,
    Open,
}

#[derive(Clone, Copy, Debug)]
struct Opening {
    id: u64,
    before: SessionState,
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

    pub(super) fn opens_session(&mut self, id: u64) {
        self.opening = Some(Opening {
            id,
            before: self.session,
        });
        self.session = SessionState::Unopened;
    }

    pub(super) const fn session(&self) -> SessionState {
        self.session
    }

    pub(super) fn forget(&mut self, id: u64) {
        self.waiting.remove(&id);
        if let Some(opening) = self.opening.take_if(|opening| opening.id == id) {
            self.session = opening.before;
        }
    }

    pub(super) fn settle(&mut self, id: u64, answer: &Answer) -> Option<SyncSender<Answer>> {
        if let Some(opening) = self.opening.take_if(|opening| opening.id == id) {
            self.session = if answer.is_ok() {
                SessionState::Open
            } else {
                opening.before
            };
        }
        self.waiting.remove(&id)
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
    finished: bool,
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
            finished: false,
            answer_type: PhantomData,
        }
    }

    fn cancel_request(&self) {
        let Ok(number) = i64::try_from(self.id) else {
            return;
        };
        let line = json_line(&OutgoingNotification::new(
            methods::CANCEL_REQUEST,
            &CancelRequestNotification {
                request_id: RequestId::Number(number),
            },
        ));
        if self.outbox.send(Outgoing::Line(line)).is_err() {
            debug!("the ACP agent is gone before a cancel request");
        }
    }
}

impl<R: DeserializeOwned> Pending<R> {
    /// # Errors
    ///
    /// Returns [`AcpError::Refused`] when the agent answers with an error, [`AcpError::Gone`] when
    /// its output ends first and [`AcpError::Shape`] when the answer does not read as `R`.
    pub fn wait(mut self) -> Result<R, AcpError> {
        let Ok(answer) = self.answer.recv() else {
            self.finished = true;
            return Err(AcpError::Gone);
        };
        self.finished = true;
        read_answer(answer)
    }

    /// # Errors
    ///
    /// As [`Pending::wait`], and [`AcpError::Timeout`] when no answer comes within `timeout`.
    pub fn wait_timeout(mut self, timeout: Duration) -> Result<R, AcpError> {
        let answer = match self.answer.recv_timeout(timeout) {
            Ok(answer) => {
                self.finished = true;
                answer
            }
            Err(RecvTimeoutError::Timeout) => return Err(AcpError::Timeout),
            Err(RecvTimeoutError::Disconnected) => {
                self.finished = true;
                return Err(AcpError::Gone);
            }
        };
        read_answer(answer)
    }
}

impl<R> Drop for Pending<R> {
    fn drop(&mut self) {
        self.waiters
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .forget(self.id);
        if !self.finished {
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
