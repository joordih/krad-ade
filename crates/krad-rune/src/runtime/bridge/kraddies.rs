use super::{Bridge, Request};
use crate::features::kraddies::{
    adapter::{self, Update},
    Action, Model,
};
use krad_client::InProcess;
use krad_domain::{EnvironmentData, TerminalId};
use krad_protocol::Scope;
use std::time::Duration;

pub(super) enum Change {
    State(Update),
    Opened(Box<EnvironmentData>, TerminalId),
}

pub(super) fn run(
    client: &InProcess,
    action: Action,
    environments: &mut [EnvironmentData],
) -> Option<Change> {
    let update = adapter::run(client, action)?;
    let Update::ChatOpened {
        kraddie,
        environment,
    } = update
    else {
        return Some(Change::State(update));
    };
    let opened = client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(Duration::from_secs(3))
        .ok()
        .and_then(|snapshot| {
            snapshot
                .environments
                .into_iter()
                .find(|env| env.name == environment)
        })
        .and_then(|env| {
            let previous = environments
                .iter_mut()
                .find(|item| item.name == environment)?;
            let mut candidates = env
                .kraddie_sessions(&kraddie)
                .filter(|session| previous.session(session.id).is_none());
            let session = candidates.next()?;
            if candidates.next().is_some() {
                return None;
            }
            let id = session.tiles().next()?;
            drop(candidates);
            previous.clone_from(&env);
            Some(Change::Opened(Box::new(env), id))
        });
    Some(opened.unwrap_or_else(|| {
        Change::State(Update::Failed(
            "Could not identify the newly opened chat.".into(),
        ))
    }))
}

impl Bridge {
    pub(crate) fn poll_companions(
        &mut self,
        model: &mut Model,
        saved: bool,
    ) -> (bool, Option<(Box<EnvironmentData>, TerminalId)>) {
        if !self.connected {
            self.companions.clear();
            return (
                model.refuse_all(self.offline.as_deref().unwrap_or("Runtime unavailable")),
                None,
            );
        }
        let mut changed = false;
        let mut opened = None;
        for change in self.companions.drain(..) {
            match change {
                Change::Opened(data, id) => opened = Some((data, id)),
                Change::State(Update::Loaded(snapshot))
                    if saved && !model.has_snapshot() && snapshot.kraddies.is_empty() =>
                {
                    continue
                }
                Change::State(update) => model.apply(update),
            }
            changed = true;
        }
        if saved && !model.has_snapshot() {
            let refused = model
                .refuse_all("Saved Kraddies are read only until the runtime loads this profile.");
            return (changed || refused, opened);
        }
        while let Some(action) = model.take_action() {
            let sent = self.link.as_ref().is_some_and(|link| {
                link.send
                    .send(Request::Kraddie(Box::new(action.clone())))
                    .is_ok()
            });
            if !sent {
                model.apply(Update::Refused {
                    action,
                    message: "Runtime unavailable".into(),
                });
            }
            changed = true;
        }
        (changed, opened)
    }
}
