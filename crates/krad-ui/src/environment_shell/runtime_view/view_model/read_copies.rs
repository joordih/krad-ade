use krad_domain::EnvironmentName;
use krad_protocol::EventKind;
use std::rc::Rc;

use super::super::NodesMoved;
use super::{Heard, ViewModel};

impl ViewModel {
    pub(super) fn fold_read_copies(&mut self, kind: EventKind) {
        match kind {
            kind @ (EventKind::EnvironmentOpened { .. }
            | EventKind::EnvironmentChanged { .. }
            | EventKind::EnvironmentClosed { .. }
            | EventKind::EnvironmentsOrdered { .. }) => {
                Rc::make_mut(&mut self.environments).heard(&kind);
                self.fold_shown(&kind);
                self.heard(Heard::Event(kind));
            }
            EventKind::KraddieChanged { kraddie } => {
                self.kraddies.changed(&kraddie);
                self.heard(Heard::Event(EventKind::KraddieChanged { kraddie }));
            }
            EventKind::KraddieRemoved { kraddie } => {
                self.kraddies.removed(&kraddie);
                self.heard(Heard::Event(EventKind::KraddieRemoved { kraddie }));
            }
            EventKind::GitRead(read) => {
                if let Some(moved) = self.git.read(read) {
                    self.heard(Heard::GitMoved(moved));
                }
            }
            EventKind::DigestsChanged(owned) => {
                self.kraddies.digests(&owned);
                self.heard(Heard::Event(EventKind::DigestsChanged(owned)));
            }
            kind => {
                if kind.chat().is_some() {
                    Rc::make_mut(&mut self.chats).heard(&kind);
                }
                self.heard(Heard::Event(kind));
            }
        }
    }

    fn fold_shown(&mut self, kind: &EventKind) {
        match kind {
            EventKind::EnvironmentOpened { environment } => {
                let moved = self.shown.opened(environment);
                self.nodes_moved(&environment.name, moved);
            }
            EventKind::EnvironmentChanged {
                environment,
                changes,
                answers,
            } => {
                if let Some(runtime) = self.environments.get(environment) {
                    let moved = self.shown.heard(environment, changes, *answers, runtime);
                    self.nodes_moved(environment, moved);
                }
            }
            EventKind::EnvironmentClosed { environment } => self.shown.closed(environment),
            EventKind::EnvironmentsOrdered { order } => self.shown.ordered(order),
            _ => {}
        }
    }

    pub(super) fn nodes_moved(&mut self, environment: &EnvironmentName, moved: NodesMoved) {
        if !moved.is_empty() {
            self.heard(Heard::NodesMoved {
                environment: environment.clone(),
                moved,
            });
        }
    }
}

#[cfg(test)]
mod tests;
