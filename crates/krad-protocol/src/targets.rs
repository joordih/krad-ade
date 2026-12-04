use krad_domain::TargetKind;
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum TargetCommand {
    Resolve {
        kinds: Vec<TargetKind>,
        queries: Vec<String>,
    },
    Complete {
        kinds: Vec<TargetKind>,
        prefix: String,
    },
    #[cfg_attr(feature = "ts", ts(skip))]
    #[serde(other)]
    Unknown,
}
