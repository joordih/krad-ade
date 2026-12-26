use crate::config_dir::config_dir;
use crate::layout::write_atomically;
use krad_domain::GroupId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Error, ErrorKind};
use std::path::PathBuf;

const FOLDED_PROJECTS_FILE_NAME: &str = "folded-projects.json";
const NO_CONFIG_DIR: &str = "no config directory";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FoldedProjects(BTreeMap<String, Vec<GroupId>>);

impl FoldedProjects {
    #[must_use]
    pub fn contains(&self, workspace: &str, project: GroupId) -> bool {
        self.0
            .get(workspace)
            .is_some_and(|folded| folded.contains(&project))
    }

    pub fn fold(&mut self, workspace: &str, project: GroupId) {
        if !self.contains(workspace, project) {
            self.0
                .entry(workspace.to_owned())
                .or_default()
                .push(project);
        }
    }

    pub fn unfold(&mut self, workspace: &str, project: GroupId) {
        if let Some(folded) = self.0.get_mut(workspace) {
            folded.retain(|kept| *kept != project);
            if folded.is_empty() {
                self.0.remove(workspace);
            }
        }
    }
}

fn folded_projects_file_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(FOLDED_PROJECTS_FILE_NAME))
}

#[must_use]
pub fn read_folded_projects() -> FoldedProjects {
    folded_projects_file_path()
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// # Errors
///
/// Fails when there is no config folder, or it cannot be written.
pub fn write_folded_projects(projects: &FoldedProjects) -> std::io::Result<()> {
    let path = folded_projects_file_path()
        .ok_or_else(|| Error::new(ErrorKind::NotFound, NO_CONFIG_DIR))?;
    let bytes = serde_json::to_vec_pretty(projects)
        .map_err(|error| Error::new(ErrorKind::InvalidData, error))?;
    write_atomically(&path, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_is_kept_per_workspace_and_survives_a_round_trip() -> serde_json::Result<()> {
        let mut projects = FoldedProjects::default();
        projects.fold("main", GroupId(1));
        projects.fold("main", GroupId(1));
        projects.fold("other", GroupId(2));
        assert!(projects.contains("main", GroupId(1)));
        assert!(!projects.contains("other", GroupId(1)));
        let bytes = serde_json::to_vec(&projects)?;
        assert_eq!(serde_json::from_slice::<FoldedProjects>(&bytes)?, projects);
        projects.unfold("main", GroupId(1));
        projects.unfold("other", GroupId(2));
        assert_eq!(projects, FoldedProjects::default());
        Ok(())
    }
}
