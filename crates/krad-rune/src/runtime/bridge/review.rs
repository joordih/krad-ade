use super::{Bridge, Request};
use crate::features::review::{Model, Target};
use futures::{FutureExt, StreamExt};
use krad_client::{Feeds, InProcess, RuntimeClient};
use krad_domain::CodeHost;
use krad_protocol::{
    CodeHostCommand, CodeHostLogin, Command, EventKind, Feed, Reply, RequestId, ReviewAnswered,
};
use std::{
    sync::mpsc::{channel, Receiver, Sender, TryRecvError},
    time::{Duration, Instant},
};

enum Answer {
    Review(Box<ReviewAnswered>),
    Login(CodeHostLogin),
    Failed(String),
}

enum Delivery {
    Review(Sender<Answer>),
    Issues(Sender<Result<Vec<krad_domain::review::Issue>, String>>),
}

impl Delivery {
    fn send(&self, answer: Answer) -> Result<(), ()> {
        use krad_protocol::{Fetched, ReviewAnswer};
        match self {
            Self::Review(reply) => reply.send(answer).map_err(|_| ()),
            Self::Issues(reply) => {
                let result = match answer {
                    Answer::Review(answer) => match answer.answer {
                        ReviewAnswer::Issues {
                            issues: Fetched::Ready(items),
                        } => Ok(items),
                        ReviewAnswer::Issues {
                            issues: Fetched::Failed(message),
                        } => Err(message),
                        _ => Err("Unexpected issue response.".into()),
                    },
                    Answer::Failed(message) => Err(message),
                    Answer::Login(_) => Err("Sign in to your code host first.".into()),
                };
                reply.send(result).map_err(|_| ())
            }
        }
    }
}

pub(super) struct Job {
    command: Command,
    reply: Delivery,
}

pub(super) struct Pending {
    id: RequestId,
    host: Option<CodeHost>,
    reply: Delivery,
    feed: Feeds,
    deadline: Instant,
}

impl Job {
    pub(super) fn start(self, client: &InProcess) -> Option<Pending> {
        let host = match &self.command {
            Command::CodeHost(CodeHostCommand::SignIn { with }) => Some(with.host()),
            Command::Review(_) => None,
            _ => return None,
        };
        let id = client.next_request();
        let feed = client.subscribe(None);
        let failure = match client
            .handle()
            .send(id, self.command)
            .wait_timeout(Duration::from_secs(3))
        {
            Ok(Reply::Accepted) => {
                let timeout = if host.is_some() {
                    Duration::from_mins(15)
                } else {
                    Duration::from_mins(1)
                };
                return Some(Pending {
                    id,
                    host,
                    reply: self.reply,
                    feed,
                    deadline: Instant::now() + timeout,
                });
            }
            Ok(Reply::Refused { message, .. }) => message,
            Err(error) => error.to_string(),
        };
        let _ = self.reply.send(Answer::Failed(failure));
        None
    }
}

impl Pending {
    pub(super) fn done(&mut self) -> bool {
        if Instant::now() >= self.deadline {
            let _ = self.reply.send(Answer::Failed(
                "Review request timed out. Refresh to check its status.".into(),
            ));
            return true;
        }
        for _ in 0..256 {
            let Some(frame) = self.feed.next().now_or_never() else {
                return false;
            };
            let Some(frame) = frame else { return true };
            let Feed::Event(event) = frame else { continue };
            match event.kind {
                EventKind::ReviewAnswered(answer)
                    if self.host.is_none() && answer.request == self.id =>
                {
                    let _ = self.reply.send(Answer::Review(answer));
                    return true;
                }
                EventKind::CodeHostLogin(login) if Some(login.host) == self.host => {
                    let done = login.news.is_some();
                    if self.reply.send(Answer::Login(login)).is_err() || done {
                        return true;
                    }
                }
                _ => {}
            }
        }
        false
    }
}

#[derive(Default)]
pub(super) struct Review {
    target: Option<Target>,
    input: Option<Receiver<Answer>>,
}

impl Bridge {
    pub(crate) fn issues(
        &self,
        environment: String,
        root: std::path::PathBuf,
    ) -> crate::ui::Load<Vec<krad_domain::review::Issue>> {
        use crate::ui::Load;
        let (sender, receiver) = channel();
        let command = Command::Review(krad_protocol::ReviewCommand {
            environment: krad_domain::EnvironmentName::new(environment),
            root,
            act: krad_protocol::ReviewAct::Issues,
        });
        let request = Request::Review(Box::new(Job {
            command,
            reply: Delivery::Issues(sender),
        }));
        if self.connected()
            && !self.read_only()
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(request).is_ok())
        {
            Load::Pending(receiver)
        } else {
            Load::Failed("Runtime unavailable".into())
        }
    }

    pub(crate) fn pause_review(&mut self, model: &mut Model) -> bool {
        self.review.input = None;
        model.disconnect()
    }

    pub(crate) fn poll_review(
        &mut self,
        model: &mut Model,
        target: Option<Target>,
        tx: &mut rune::Tx,
    ) -> bool {
        let visible = target.is_some();
        if let Some(target) = target {
            if !self.connected || self.read_only() {
                return self.pause_review(model);
            }
            if !self
                .review
                .target
                .as_ref()
                .is_some_and(|prior| prior.is_at(&target.environment, &target.root))
            {
                self.review.input = None;
                self.review.target = Some(target.clone());
            }
            model.open(target);
        } else if self.review.target.is_none() {
            return false;
        } else if !model.write_pending() {
            self.review.target = None;
            return self.pause_review(model);
        }
        let mut changed = false;
        if let Some(input) = &self.review.input {
            match input.try_recv() {
                Ok(Answer::Login(login)) => {
                    model.apply_login(&login);
                    if login.news.is_some() {
                        self.review.input = None;
                    }
                    changed = true;
                }
                Ok(Answer::Review(answer)) => {
                    changed = model.apply_answered(*answer);
                    self.review.input = None;
                }
                Ok(Answer::Failed(message)) => {
                    model.apply_refused(message);
                    self.review.input = None;
                    changed = true;
                }
                Err(TryRecvError::Disconnected) => {
                    model.apply_refused("Review disconnected".into());
                    self.review.input = None;
                    changed = true;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if self.review.input.is_none() {
            if !visible {
                self.review.target = None;
                return model.disconnect();
            }
            if let Some(command) = model.take_command() {
                let (reply, input) = channel();
                let request = Request::Review(Box::new(Job {
                    command,
                    reply: Delivery::Review(reply),
                }));
                if self
                    .link
                    .as_ref()
                    .is_some_and(|link| link.send.send(request).is_ok())
                {
                    self.review.input = Some(input);
                } else {
                    model.apply_refused("Runtime unavailable".into());
                }
                changed = true;
            }
        }
        if self.review.input.is_some() {
            tx.wake_after(Duration::from_millis(100));
        }
        changed
    }
}

#[cfg(test)]
impl Bridge {
    pub(crate) fn review_fixture() -> (Self, impl FnOnce(ReviewAnswered) -> bool) {
        let (bridge, input, _output) = super::tests::setup();
        (bridge, move |answer| {
            let Ok(Request::Review(job)) = input.try_recv() else {
                return false;
            };
            job.reply.send(Answer::Review(Box::new(answer))).is_ok()
        })
    }
}
