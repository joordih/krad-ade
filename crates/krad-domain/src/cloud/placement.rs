use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::PathBuf;

use super::{CloudProcessId, CloudRunnerId, JournalOffset, REDACTED};
use crate::{EnvironmentName, GroupId};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct HostedOrigin {
    pub environment: EnvironmentName,
    pub group: GroupId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CloudPlacement {
    pub runner: CloudRunnerId,
    pub repo_dir: PathBuf,
    pub worktree: PathBuf,
    pub branch: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<HostedOrigin>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CloudProcess {
    pub id: CloudProcessId,
    pub offset: JournalOffset,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct OpencodePassword(String);

impl OpencodePassword {
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl From<String> for OpencodePassword {
    fn from(password: String) -> Self {
        Self(password)
    }
}

impl fmt::Debug for OpencodePassword {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(REDACTED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opencode_password_is_never_printed() -> serde_json::Result<()> {
        let raw: String = std::iter::repeat_n('x', 8).collect();
        let secret = OpencodePassword::from(raw.clone());
        assert_eq!(format!("{secret:?}"), REDACTED);
        assert_eq!(serde_json::to_string(&secret)?, format!(r#""{raw}""#));
        Ok(())
    }
}
