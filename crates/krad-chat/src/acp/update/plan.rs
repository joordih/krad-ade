use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::acp::ids::PlanId;
use crate::acp::lenient::readable_items;
use crate::acp::update::PlanEntry;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanUpdate {
    pub plan: PlanUpdateContent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanRemoved {
    #[serde(rename = "planId")]
    pub plan_id: PlanId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PlanUpdateContent {
    Items {
        #[serde(rename = "planId")]
        plan_id: PlanId,
        #[serde(default, deserialize_with = "readable_items")]
        entries: Vec<PlanEntry>,
    },
    Markdown {
        #[serde(rename = "planId")]
        plan_id: PlanId,
        content: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<PathBuf>,
    },
    #[serde(other)]
    Unknown,
}
