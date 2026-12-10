mod card;
mod loader;
mod tab;
mod viewer;

use a2ui_core::{ActionPayload, DeleteSurfacePayload, PROTOCOL_VERSION};
use a2ui_gpui::{A2uiRuntime, SurfaceView};
use gpui_kit::{Entity, SharedString, Subscription};
use krad_domain::agents_api::{writes_artifacts, ArtifactWriteResult};
use krad_domain::{
    ArtifactId, ArtifactTab, EnvironmentName, ImageHost, ShownOutput, TerminalId, TerminalNode,
    ToolCall,
};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ArtifactVersion {
    pub(super) artifact: ArtifactId,
    pub(super) version: u64,
}

pub(super) struct ReadyArtifact {
    title: SharedString,
    description: Option<SharedString>,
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

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct ArtifactKey {
    environment: EnvironmentName,
    terminal: TerminalId,
}

impl ArtifactKey {
    fn new(environment: &EnvironmentName, terminal: TerminalId) -> Self {
        Self {
            environment: environment.clone(),
            terminal,
        }
    }
}

pub(super) struct ShownArtifact {
    chat: TerminalId,
    artifact: ArtifactId,
    asked: Option<u64>,
    runtime: Option<Entity<A2uiRuntime>>,
    loader: Option<Arc<loader::ArtifactLoader>>,
    load: ArtifactLoad,
}

impl ShownArtifact {
    fn new(chat: TerminalId, artifact: ArtifactId, asked: Option<u64>) -> Self {
        Self {
            chat,
            artifact,
            asked,
            runtime: None,
            loader: None,
            load: ArtifactLoad::Reading,
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct ArtifactTabChanges {
    adopt: Vec<(ArtifactKey, ArtifactTab)>,
    drop: Vec<ArtifactKey>,
}

impl ArtifactTabChanges {
    fn is_empty(&self) -> bool {
        self.adopt.is_empty() && self.drop.is_empty()
    }
}

#[derive(Default)]
pub(super) struct ArtifactViewer {
    shown: HashMap<ArtifactKey, ShownArtifact>,
    allowed_hosts: loader::AllowedHosts,
}

impl ArtifactViewer {
    pub(super) fn allowed_hosts(&self) -> loader::AllowedHosts {
        Arc::clone(&self.allowed_hosts)
    }

    pub(super) fn sync_hosts(&mut self, hosts: &[ImageHost]) {
        loader::allow(&self.allowed_hosts, hosts);
    }
}

fn display_version(load: &ArtifactLoad, asked: Option<u64>) -> Option<u64> {
    match load {
        ArtifactLoad::Ready(ready) => Some(ready.version),
        ArtifactLoad::Reading => asked,
        ArtifactLoad::Failed(_) => None,
    }
}

fn shows_version(load: &ArtifactLoad, asked: Option<u64>, version: u64) -> bool {
    display_version(load, asked) == Some(version)
}

#[derive(Serialize)]
struct DeleteSurfaceMessage {
    version: &'static str,
    #[serde(rename = "deleteSurface")]
    delete_surface: DeleteSurfacePayload,
}

fn delete_surface_messages(surface_ids: &[String]) -> Result<Vec<Value>, serde_json::Error> {
    surface_ids
        .iter()
        .map(|surface_id| {
            serde_json::to_value(DeleteSurfaceMessage {
                version: PROTOCOL_VERSION,
                delete_surface: DeleteSurfacePayload {
                    surface_id: surface_id.clone(),
                },
            })
        })
        .collect()
}

fn wants_the_newest(load: &ArtifactLoad) -> bool {
    match load {
        ArtifactLoad::Reading => false,
        ArtifactLoad::Failed(_) => true,
        ArtifactLoad::Ready(ready) => shows_the_latest(&ready.versions, ready.version),
    }
}

fn shows_the_latest(versions: &[u64], version: u64) -> bool {
    versions.iter().max() == Some(&version)
}

fn retitles(node_title: &str, artifact_title: &str) -> bool {
    !artifact_title.is_empty() && artifact_title != node_title
}

fn plan_artifact_tabs(
    environment: &EnvironmentName,
    nodes: &[TerminalNode],
    stated: &HashMap<ArtifactKey, ShownArtifact>,
) -> ArtifactTabChanges {
    let mut changes = ArtifactTabChanges::default();
    let mut kept = 0;
    for node in nodes {
        let Some(tab) = &node.artifact else {
            continue;
        };
        let key = ArtifactKey::new(environment, node.id);
        if stated.contains_key(&key) {
            kept += 1;
        } else {
            changes.adopt.push((key, tab.clone()));
        }
    }
    let stated_here = stated
        .keys()
        .filter(|key| key.environment == *environment)
        .count();
    if kept < stated_here {
        changes.drop = stated
            .keys()
            .filter(|key| {
                key.environment == *environment
                    && !nodes
                        .iter()
                        .any(|node| node.id == key.terminal && node.artifact.is_some())
            })
            .cloned()
            .collect();
    }
    changes
}

pub(super) fn written_artifact(
    call: &ToolCall,
    output: Option<&ShownOutput>,
) -> Option<ArtifactVersion> {
    if !writes_artifacts(&call.name) {
        return None;
    }
    let answer: ArtifactWriteResult = serde_json::from_str(output?.text.trim()).ok()?;
    Some(ArtifactVersion {
        artifact: answer.artifact_id,
        version: answer.version,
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
