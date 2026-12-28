use super::{Invite, Order, Place, Reach, Status, Update};
use krad_client::InProcess;
use krad_web_listener::Connect;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

const THREAD: &str = "rune-connect";
const STOPPED: &str = "Krad Connect stopped. Reopen Krad to use it.";
const PAIRING_PACE: Duration = Duration::from_secs(1);
const QUIET_PACE: Duration = Duration::from_secs(15);

pub(crate) struct Host {
    orders: Option<Sender<Order>>,
    updates: Receiver<Update>,
    worker: Option<JoinHandle<()>>,
}

impl Host {
    pub(crate) fn start(client: &InProcess, config: &Path) -> Self {
        let (orders, taken) = channel();
        let (told, updates) = channel();
        let worker = Connect::new(client.handle().clone(), config).and_then(|mut connect| {
            std::thread::Builder::new()
                .name(THREAD.to_owned())
                .spawn(move || work(&mut connect, &taken, &told))
        });
        Self {
            orders: Some(orders),
            updates,
            worker: worker
                .inspect_err(|error| tracing::warn!(%error, "Krad Connect did not start"))
                .ok(),
        }
    }

    pub(crate) fn order(&self, order: &Order) -> Result<(), Update> {
        self.orders
            .as_ref()
            .and_then(|orders| orders.send(order.clone()).ok())
            .ok_or_else(|| Update::Failed(STOPPED.to_owned()))
    }

    pub(crate) fn updates(&self) -> impl Iterator<Item = Update> + '_ {
        self.updates.try_iter()
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.orders = None;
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
        (None, Ok(_)) => Update::Failed(STOPPED.to_owned()),
        (_, Err(error)) => Update::Failed(error.to_string()),
    }
}

fn follow(connect: &mut Connect, order: Order) -> Option<Update> {
    let done = match order {
        Order::Report => Ok(()),
        Order::TurnOn(Place::Tailnet) => connect.turn_on(),
        Order::TurnOn(Place::ThisComputer) => connect.turn_on_local(),
        Order::TurnOff => connect.turn_off(),
        Order::Invite => return Some(invite(connect)),
        Order::Forget(install) => connect.forget(&install),
    };
    done.err().map(|error| Update::Failed(error.to_string()))
}

fn work(connect: &mut Connect, orders: &Receiver<Order>, told: &Sender<Update>) {
    connect.resume();
    let mut shown = None;
    let mut pairing_until = SystemTime::UNIX_EPOCH;
    let mut resumed = Instant::now();
    loop {
        let pairing = SystemTime::now() < pairing_until;
        let order = match orders.recv_timeout(if pairing { PAIRING_PACE } else { QUIET_PACE }) {
            Ok(order) => Some(order),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if order == Some(Order::Report) {
            shown = None;
        }
        if order.is_none() && resumed.elapsed() >= QUIET_PACE {
            connect.resume();
            resumed = Instant::now();
        }
        let answer = order.and_then(|order| follow(connect, order));
        if let Some(Update::Invited(invite)) = &answer {
            pairing_until = invite.expires.into();
        }
        let now = status(connect);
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
