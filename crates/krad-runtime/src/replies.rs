use futures::channel::oneshot;
use krad_protocol::{Answer, ErrorCode, Reply};

#[derive(Debug)]
pub(crate) struct AnswerSink(Option<oneshot::Sender<Answer>>);

impl AnswerSink {
    pub(crate) const fn new(sender: Option<oneshot::Sender<Answer>>) -> Self {
        Self(sender)
    }

    pub(crate) const fn none() -> Self {
        Self(None)
    }

    pub(crate) fn deliver(self, answer: Answer) {
        let Some(sender) = self.0 else {
            return;
        };
        if let Err(unheard) = sender.send(answer) {
            tracing::trace!(?unheard, "a client left before its answer");
        }
    }

    pub(crate) fn is_canceled(&self) -> bool {
        self.0.as_ref().is_some_and(oneshot::Sender::is_canceled)
    }
}

pub(crate) fn refused(code: ErrorCode, message: &str) -> Reply {
    Reply::refused(code, message)
}

pub(crate) fn answer_to<T: std::fmt::Debug>(reply: oneshot::Sender<T>, answer: T) {
    if let Err(unheard) = reply.send(answer) {
        tracing::trace!(?unheard, "a client left before its answer");
    }
}
