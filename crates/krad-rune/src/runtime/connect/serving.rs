mod preparation;

use super::{Invite, Operation, Order, Place, Reach, Status, Update};
use krad_client::InProcess;
use krad_web_listener::{Cancellation, Connect, WebAccess};
use preparation::{Preparation, Prepared};
use std::io;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

const THREAD: &str = "rune-connect";
const STOPPED: &str = "Krad Connect stopped. Reopen Krad to use it.";
const PAIRING_PACE: Duration = Duration::from_secs(1);
const QUIET_PACE: Duration = Duration::from_secs(15);

enum Message {
    Order(Order),
    Prepared(Prepared),
    Stop,
}

pub(crate) struct Host {
    messages: Sender<Message>,
    updates: Receiver<Update>,
    worker: Option<JoinHandle<()>>,
}

impl Host {
    pub(crate) fn start(client: &InProcess, config: &Path) -> Self {
        Self::start_with(client, config, Connect::tailnet)
    }

    fn start_with<P>(client: &InProcess, config: &Path, tailnet: impl FnOnce(&Connect) -> P) -> Self
    where
        P: Fn(&Cancellation) -> io::Result<WebAccess> + Clone + Send + 'static,
    {
        let (messages, taken) = channel();
        let (told, updates) = channel();
        let answers = messages.clone();
        let worker = Connect::new(client.handle().clone(), config).and_then(|connect| {
            let worker = Worker {
                tailnet: tailnet(&connect),
                connect,
                answers,
                preparing: None,
                offered: None,
            };
            std::thread::Builder::new()
                .name(THREAD.to_owned())
                .spawn(move || worker.work(&taken, &told))
        });
        Self {
            messages,
            updates,
            worker: worker
                .inspect_err(|error| tracing::warn!(%error, "Krad Connect did not start"))
                .ok(),
        }
    }

    pub(crate) fn order(&self, order: &Order) -> Result<(), Update> {
        if let Order::CancelTailnet(request) = order {
            request.cancel();
        }
        self.messages
            .send(Message::Order(order.clone()))
            .map_err(|_| Update::Failed(Operation::Serving, STOPPED.to_owned()))
    }

    pub(crate) fn updates(&self) -> impl Iterator<Item = Update> + '_ {
        self.updates.try_iter()
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        if self.messages.send(Message::Stop).is_err() {
            tracing::debug!("Krad Connect had already stopped");
        }
        if let Some(worker) = self.worker.take() {
            if worker.join().is_err() {
                tracing::warn!("Krad Connect ended with a panic");
            }
        }
    }
}

fn status(connect: &Connect) -> Status {
    let place = if connect.is_local() {
        Place::ThisComputer
    } else {
        Place::Tailnet
    };
    let reach = match (connect.address(), connect.problem()) {
        (Some(address), _) => Reach::Serving(place, address.to_owned()),
        (None, Some(problem)) => Reach::Waiting(place, problem.to_owned()),
        (None, None) => Reach::Off,
    };
    Status {
        reach,
        devices: connect.devices(),
    }
}

fn invite(connect: &Connect) -> Update {
    match (connect.address(), connect.invite()) {
        (Some(address), Ok((code, expires))) => Update::Invited(Invite {
            address: address.to_owned(),
            machine: connect.machine(),
            code,
            expires,
        }),
        (None, Ok(_)) => Update::Failed(Operation::Inviting, STOPPED.to_owned()),
        (_, Err(error)) => Update::Failed(Operation::Inviting, error.to_string()),
    }
}

struct Offered {
    request: Cancellation,
    access: WebAccess,
}

struct Worker<P> {
    connect: Connect,
    tailnet: P,
    answers: Sender<Message>,
    preparing: Option<Preparation>,
    offered: Option<Offered>,
}

impl<P> Worker<P>
where
    P: Fn(&Cancellation) -> io::Result<WebAccess> + Clone + Send + 'static,
{
    fn prepare_tailnet(&mut self, request: Cancellation) -> io::Result<()> {
        if request.is_cancelled() {
            return Ok(());
        }
        let answers = self.answers.clone();
        let preparation = Preparation::start(request, self.tailnet.clone(), move |prepared| {
            if answers.send(Message::Prepared(prepared)).is_err() {
                tracing::debug!("Krad Connect stopped before Tailscale answered");
            }
        })?;
        self.preparing = Some(preparation);
        Ok(())
    }

    fn cancel_tailnet(&mut self, request: &Cancellation) {
        self.preparing.take_if(|asked| asked.request == *request);
        self.offered.take_if(|offer| offer.request == *request);
    }

    fn serve_tailnet(&mut self, request: &Cancellation) -> io::Result<()> {
        match self.offered.take_if(|offer| offer.request == *request) {
            Some(offer) if !request.is_cancelled() => self.connect.turn_on(&offer.access),
            _ => Ok(()),
        }
    }

    fn follow(&mut self, order: Order) -> Option<Update> {
        if matches!(
            order,
            Order::TurnOnLocal | Order::TurnOnTailnet(_) | Order::TurnOff
        ) {
            self.preparing = None;
            self.offered = None;
        }
        let operation = order.operation();
        let done = match order {
            Order::Report => Ok(()),
            Order::TurnOnTailnet(request) => self.prepare_tailnet(request),
            Order::ServeTailnet(request) => self.serve_tailnet(&request),
            Order::CancelTailnet(request) => {
                self.cancel_tailnet(&request);
                Ok(())
            }
            Order::TurnOnLocal => self.connect.turn_on_local(),
            Order::TurnOff => self.connect.turn_off(),
            Order::Invite => return Some(invite(&self.connect)),
            Order::Forget(install) => self.connect.forget(&install),
        };
        failure(operation, done)
    }

    fn finish(&mut self, prepared: Prepared) -> Option<Update> {
        let Prepared { request, access } = prepared;
        if request.is_cancelled() {
            return None;
        }
        if let Some(answered) = self.preparing.take_if(|asked| asked.request == request) {
            answered.finish();
        }
        match access {
            Ok(access) => {
                self.offered = Some(Offered {
                    request: request.clone(),
                    access,
                });
                Some(Update::Ready(request))
            }
            Err(error) => failure(Operation::Serving, Err(error)),
        }
    }

    fn work(mut self, messages: &Receiver<Message>, told: &Sender<Update>) {
        self.connect.resume();
        let mut shown = None;
        let mut pairing_until = SystemTime::UNIX_EPOCH;
        let mut resumed = Instant::now();
        loop {
            let pairing = SystemTime::now() < pairing_until;
            let pace = if pairing { PAIRING_PACE } else { QUIET_PACE };
            let answer = match messages.recv_timeout(pace) {
                Ok(Message::Order(order)) => {
                    if matches!(
                        order,
                        Order::Report
                            | Order::TurnOff
                            | Order::ServeTailnet(_)
                            | Order::CancelTailnet(_)
                    ) {
                        shown = None;
                    }
                    self.follow(order)
                }
                Ok(Message::Prepared(prepared)) => self.finish(prepared),
                Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {
                    if resumed.elapsed() >= QUIET_PACE {
                        self.connect.resume();
                        resumed = Instant::now();
                    }
                    None
                }
            };
            if let Some(Update::Invited(invite)) = &answer {
                pairing_until = invite.expires.into();
            }
            let now = status(&self.connect);
            let changed = shown.as_ref() != Some(&now);
            if changed {
                shown = Some(now.clone());
            }
            let news = changed
                .then_some(Update::Status(now))
                .into_iter()
                .chain(answer);
            for update in news {
                if told.send(update).is_err() {
                    return;
                }
            }
        }
    }
}

fn failure(operation: Operation, done: io::Result<()>) -> Option<Update> {
    done.err()
        .map(|error| Update::Failed(operation, error.to_string()))
}

#[cfg(test)]
mod tests;
