mod card;
mod loader;
mod sheet;
mod viewer;

use a2ui_core::ActionPayload;
use a2ui_gpui::{A2uiRuntime, SurfaceView};
use gpui_kit::{Entity, Subscription};
use krad_domain::{ShownOutput, TerminalId, ToolCall};
use krad_protocol::ArtifactId;
use serde_json::Value;

use super::surface::ChatPlace;

const WRITE_TOOLS: [&str; 2] = ["create_artifact", "update_artifact"];
const ARTIFACT_ID_FIELD: &str = "artifact_id";
const VERSION_FIELD: &str = "version";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct WrittenArtifact {
    pub(super) artifact: ArtifactId,
    pub(super) version: u64,
}

pub(super) struct ReadyArtifact {
    title: String,
    version: u64,
    versions: Vec<u64>,
    surface: Entity<SurfaceView>,
    _actions: Subscription,
}

pub(super) enum ArtifactLoad {
    Reading,
    Ready(ReadyArtifact),
    Failed(String),
}

pub(super) struct ShownArtifact {
    place: ChatPlace,
    chat: TerminalId,
    artifact: ArtifactId,
    asked: Option<u64>,
    load: ArtifactLoad,
}

#[derive(Default)]
pub(super) struct ArtifactViewer {
    runtime: Option<Entity<A2uiRuntime>>,
    shown: Option<ShownArtifact>,
}

fn writes_artifacts(tool: &str) -> bool {
    WRITE_TOOLS.iter().any(|written| tool.ends_with(written))
}

pub(super) fn written_artifact(
    call: &ToolCall,
    output: Option<&ShownOutput>,
) -> Option<WrittenArtifact> {
    if !writes_artifacts(&call.name) {
        return None;
    }
    let outcome: Value = serde_json::from_str(output?.text.trim()).ok()?;
    Some(WrittenArtifact {
        artifact: ArtifactId::new(outcome.get(ARTIFACT_ID_FIELD)?.as_str()?.to_owned()),
        version: outcome.get(VERSION_FIELD)?.as_u64()?,
    })
}

fn action_prompt(artifact: &ArtifactId, version: u64, action: &ActionPayload) -> String {
    let context = Value::Object(action.context.clone());
    format!(
        "[artifact {} v{version}] action \"{}\" from {}\ncontext: {context}",
        artifact.as_str(),
        action.name,
        action.source_component_id,
    )
}

#[cfg(test)]
mod tests;
