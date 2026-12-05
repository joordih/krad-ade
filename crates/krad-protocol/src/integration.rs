use krad_domain::{EnvironmentName, IntegrationAgent, IntegrationTask};
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum IntegrationCommand {
    Run {
        environment: EnvironmentName,
        task: IntegrationTask,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        agents: Vec<IntegrationAgent>,
    },
    #[cfg_attr(feature = "ts", ts(skip))]
    #[serde(other)]
    Unknown,
}
