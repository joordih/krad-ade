use krad_domain::{ArtifactId, ArtifactVersion};
use serde::{Deserialize, Serialize};

use crate::AgentRef;

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum ArtifactCommand {
    List {
        chat: AgentRef,
    },
    Read {
        chat: AgentRef,
        artifact: ArtifactId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version: Option<ArtifactVersion>,
    },
    #[cfg_attr(feature = "ts", ts(skip))]
    #[serde(other)]
    Unknown,
}
