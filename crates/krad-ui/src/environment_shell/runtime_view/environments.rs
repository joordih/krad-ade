use krad_domain::{EnvironmentChange, EnvironmentData, EnvironmentName};
use krad_protocol::EventKind;

#[derive(Clone, Default)]
pub(in crate::environment_shell) struct EnvironmentsMirror(Vec<EnvironmentData>);

impl EnvironmentsMirror {
    pub(in crate::environment_shell) fn replace(&mut self, environments: Vec<EnvironmentData>) {
        self.0 = environments;
    }

    pub(in crate::environment_shell) fn all(&self) -> &[EnvironmentData] {
        &self.0
    }

    pub(in crate::environment_shell) fn get(
        &self,
        name: &EnvironmentName,
    ) -> Option<&EnvironmentData> {
        self.0.iter().find(|kept| kept.name == *name)
    }

    pub(in crate::environment_shell) fn names(&self) -> Vec<EnvironmentName> {
        self.0.iter().map(|kept| kept.name.clone()).collect()
    }

    pub(super) fn heard(&mut self, kind: &EventKind) -> bool {
        match kind {
            EventKind::EnvironmentOpened { environment } => self.opened(environment),
            EventKind::EnvironmentClosed { environment } => {
                self.0.retain(|kept| kept.name != *environment);
            }
            EventKind::EnvironmentsOrdered { order } => self.ordered(order),
            EventKind::EnvironmentChanged {
                environment,
                changes,
                ..
            } => self.changed(environment, changes),
            _ => return false,
        }
        true
    }

    fn opened(&mut self, environment: &EnvironmentData) {
        match self.find_mut(&environment.name) {
            Some(kept) => kept.clone_from(environment),
            None => self.0.push(environment.clone()),
        }
    }

    fn ordered(&mut self, order: &[EnvironmentName]) {
        self.0.sort_by_key(|kept| {
            order
                .iter()
                .position(|name| *name == kept.name)
                .unwrap_or(order.len())
        });
    }

    fn changed(&mut self, name: &EnvironmentName, changes: &[EnvironmentChange]) {
        if let Some(kept) = self.find_mut(name) {
            for change in changes {
                kept.apply(change.clone());
            }
        }
    }

    fn find_mut(&mut self, name: &EnvironmentName) -> Option<&mut EnvironmentData> {
        self.0.iter_mut().find(|kept| kept.name == *name)
    }
}
