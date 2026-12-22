use crate::{
    runtime::bridge::{Bridge, Request},
    runtime::profile::Environment,
};
use krad_client::{InProcess, RuntimeClient};
use krad_domain::{EnvironmentName, Host};
use krad_protocol::{Command, HostCommand, HostState};

impl Bridge {
    pub(crate) fn ssh_state(&self, env: &Environment) -> Option<&HostState> {
        if env.local || !self.connected() || self.read_only() {
            return None;
        }
        let catalog = &self.composer.catalog;
        let (key, host) = catalog
            .hosts
            .iter()
            .find(|(name, _)| name.as_str() == env.id)?;
        if !matches!(host, Host::Ssh { .. }) || host.to_string() != env.host {
            return None;
        }
        Some(catalog.ssh.get(key).unwrap_or(&HostState::NotShown))
    }

    pub(crate) fn connect_ssh(&self, env: &Environment) {
        let Some(state) = self.ssh_state(env) else {
            return;
        };
        let environment = EnvironmentName::new(env.id.clone());
        let command = if state.connects_when_shown() {
            HostCommand::Show { environment }
        } else if state.can_reconnect() {
            HostCommand::Reconnect { environment }
        } else {
            return;
        };
        if let Some(link) = &self.link {
            let _ = link.send.send(Request::Connect(command));
        }
    }
}

pub(in crate::runtime::bridge) fn connect(client: &InProcess, command: HostCommand) {
    client.post(Command::Host(command));
}

#[cfg(test)]
#[path = "../../../../tests/flows/bridge_catalog_ssh.rs"]
mod tests;
