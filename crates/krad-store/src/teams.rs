use crate::layout::write_atomically;
use krad_domain::{AgentPreset, Effort, ModelId};
use serde::{Deserialize, Serialize};
use std::io::{self, ErrorKind};
use std::path::Path;

const PROFILES: &str = "orchestrators.json";

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct TeamProfile {
    pub name: String,
    #[serde(default)]
    pub efforts: [Option<Effort>; 4],
    pub roles: [(AgentPreset, Option<ModelId>); 4],
}

/// # Errors
///
/// Returns an error when the profiles cannot be read or decoded.
pub fn read_teams(dir: &Path) -> io::Result<Vec<TeamProfile>> {
    match std::fs::read(dir.join(PROFILES)) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// # Errors
///
/// Returns an error if another edit won or the profile file cannot be saved.
pub fn save_team(
    dir: &Path,
    original: &[TeamProfile],
    profile: TeamProfile,
) -> io::Result<Vec<TeamProfile>> {
    let mut list = read_teams(dir)?;
    if list != original {
        return Err(io::Error::other(
            "Profiles changed. Reopen the orchestrator.",
        ));
    }
    if let Some(old) = list.iter_mut().find(|old| old.name == profile.name) {
        *old = profile;
    } else {
        list.push(profile);
    }
    write_atomically(&dir.join(PROFILES), &serde_json::to_vec_pretty(&list)?)?;
    Ok(list)
}
