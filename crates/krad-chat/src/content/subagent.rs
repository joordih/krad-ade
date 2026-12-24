use std::path::PathBuf;

pub(crate) const SUBAGENTS_DIR: &str = "subagents";

pub(crate) const RECORD_EXTENSION: &str = "jsonl";

pub(crate) const META_EXTENSION: &str = "meta.json";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubagentFiles {
    pub record: PathBuf,
    pub meta: PathBuf,
}
