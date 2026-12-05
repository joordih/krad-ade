pub(crate) mod examples;

use krad_domain::PairingPermission;
use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::ids::{ProtocolRevision, ProtocolVersion};

pub const DESCRIBE_SINCE: ProtocolRevision = ProtocolRevision(3);

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CommandEntry {
    pub name: String,
    pub permission: PairingPermission,
    pub example: Command,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RuntimeCatalog {
    pub protocol: ProtocolVersion,
    pub revision: ProtocolRevision,
    pub min_revision: ProtocolRevision,
    pub commands: Vec<CommandEntry>,
}

#[must_use]
pub fn runtime_catalog() -> RuntimeCatalog {
    let commands = examples::commands()
        .into_iter()
        .filter_map(|(name, example)| {
            let example: Command = serde_json::from_value(example).ok()?;
            Some(CommandEntry {
                name: name.to_owned(),
                permission: example.permission(),
                example,
            })
        })
        .collect();
    RuntimeCatalog {
        protocol: ProtocolVersion::CURRENT,
        revision: ProtocolRevision::CURRENT,
        min_revision: ProtocolRevision::MIN,
        commands,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_example_is_in_the_catalog_with_its_permission() {
        let catalog = runtime_catalog();
        assert_eq!(catalog.commands.len(), examples::commands().len());
        assert_eq!(catalog.revision, ProtocolRevision::CURRENT);
        assert!(DESCRIBE_SINCE <= ProtocolRevision::CURRENT);
        let ping = catalog
            .commands
            .iter()
            .find(|entry| entry.name == "runtime_ping")
            .map(|entry| entry.permission);
        assert_eq!(ping, Some(PairingPermission::Read));
    }
}
