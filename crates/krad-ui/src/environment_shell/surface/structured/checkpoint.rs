use krad_domain::{EnvironmentName, GitObjectId, RewindPoint, TerminalId};
use std::path::PathBuf;

use super::super::super::EnvironmentShell;

impl EnvironmentShell {
    pub(in crate::environment_shell::surface) fn group_root(
        &self,
        env: &EnvironmentName,
        id: TerminalId,
    ) -> Option<PathBuf> {
        Some(self.envs.get(env)?.data.group_of(id)?.root.clone())
    }

    pub(in crate::environment_shell::surface) fn turn_checkpoint(
        &self,
        env: &EnvironmentName,
        id: TerminalId,
        point: &RewindPoint,
    ) -> Option<GitObjectId> {
        self.envs
            .get(env)?
            .data
            .nodes
            .iter()
            .find(|node| node.id == id)?
            .checkpoints
            .before(point)
            .cloned()
    }
}
