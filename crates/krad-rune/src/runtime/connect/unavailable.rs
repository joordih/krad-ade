use super::{Order, Status, Update};
use krad_client::InProcess;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender};

const NOT_HERE: &str = "Krad Connect is not available on Windows yet.";

pub(crate) struct Host {
    told: Sender<Update>,
    updates: Receiver<Update>,
}

impl Host {
    pub(crate) fn start(_client: &InProcess, _config: &Path) -> Self {
        let (told, updates) = channel();
        Self { told, updates }
    }

    pub(crate) fn order(&self, order: &Order) -> Result<(), Update> {
        let answer = match order {
            Order::Report => Update::Status(Status::default()),
            _ => Update::Failed(NOT_HERE.to_owned()),
        };
        self.told.send(answer).map_err(|unsent| unsent.0)
    }

    pub(crate) fn updates(&self) -> impl Iterator<Item = Update> + '_ {
        self.updates.try_iter()
    }
}
