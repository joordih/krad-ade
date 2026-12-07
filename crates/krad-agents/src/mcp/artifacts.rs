use serde_json::{json, Value};

use super::{Bus, OUTSIDE_KRAD};
use crate::protocol::{ArtifactToolInfo, ArtifactToolOutcome, Request, Response};

const READ_TOOL: &str = "read_artifact";

pub(super) fn artifact_schema(tool: &ArtifactToolInfo) -> Value {
    let reads = tool.name == READ_TOOL;
    json!({
        "name": tool.name,
        "description": tool.description,
        "inputSchema": tool.input_schema,
        "annotations": {"readOnlyHint": reads, "destructiveHint": false},
    })
}

pub(super) fn run_artifact(bus: &impl Bus, name: String, arguments: Value) -> (String, bool) {
    match bus.ask(Request::Artifact { name, arguments }) {
        Ok(Response::Artifact(answer)) => {
            (answer.text, answer.outcome == ArtifactToolOutcome::Failed)
        }
        Ok(Response::Error(error)) => (error.message, true),
        Err(message) => (message, true),
        Ok(_) => (OUTSIDE_KRAD.to_owned(), true),
    }
}
