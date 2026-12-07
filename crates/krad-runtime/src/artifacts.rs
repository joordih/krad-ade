use a2ui_core::{CatalogRegistry, Limits, BASIC_CATALOG_ID, REPORT_CATALOG_ID};
use a2ui_llm::{
    ArtifactStore, ArtifactToolDefinitions, CatalogPromptGenerator, ToolHandler, ToolOutcome,
};
use krad_domain::agents_api::{
    ArtifactToolAnswer, ArtifactToolInfo, ArtifactToolOutcome, Response,
};
use krad_domain::{Artifacts as ArtifactsSwitch, Settings};
use krad_protocol::{AgentRef, Answer, ArtifactChanged, ArtifactId, ArtifactShown, ErrorCode};
use krad_store::ArtifactFiles;
use serde_json::Value;
use std::fmt;
use std::sync::Arc;

const CREATE_TOOL: &str = "create_artifact";
const UPDATE_TOOL: &str = "update_artifact";
const NO_ARTIFACT: &str = "No artifact with that id and version";
const NAME_FIELD: &str = "name";
const DESCRIPTION_FIELD: &str = "description";
const SCHEMA_FIELD: &str = "input_schema";
const ARTIFACT_ID_FIELD: &str = "artifact_id";
const VERSION_FIELD: &str = "version";

pub(crate) struct Artifacts {
    handler: Option<Arc<ToolHandler>>,
    tools: Vec<ArtifactToolInfo>,
    prompt: String,
}

impl fmt::Debug for Artifacts {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Artifacts")
            .field("ready", &self.handler.is_some())
            .field("tools", &self.tools.len())
            .finish_non_exhaustive()
    }
}

fn tool_info(definition: &Value) -> Option<ArtifactToolInfo> {
    Some(ArtifactToolInfo {
        name: definition.get(NAME_FIELD)?.as_str()?.to_owned(),
        description: definition.get(DESCRIPTION_FIELD)?.as_str()?.to_owned(),
        input_schema: definition.get(SCHEMA_FIELD)?.clone(),
    })
}

fn tool_infos(definitions: &Value) -> Vec<ArtifactToolInfo> {
    definitions.as_array().map_or_else(Vec::new, |definitions| {
        definitions.iter().filter_map(tool_info).collect()
    })
}

impl Artifacts {
    pub(crate) fn new(files: Option<ArtifactFiles>) -> Self {
        let off = Self {
            handler: None,
            tools: Vec::new(),
            prompt: String::new(),
        };
        let Some(files) = files else {
            return off;
        };
        let catalogs = match CatalogRegistry::with_defaults() {
            Ok(catalogs) => catalogs,
            Err(error) => {
                tracing::warn!(%error, "the artifact catalogs did not load");
                return off;
            }
        };
        let tools = tool_infos(&ArtifactToolDefinitions::claude_tools(&catalogs));
        let prompt = CatalogPromptGenerator::build_system_prompt(
            &catalogs,
            &[BASIC_CATALOG_ID, REPORT_CATALOG_ID],
        );
        let store: Arc<dyn ArtifactStore> = Arc::new(files);
        Self {
            handler: Some(Arc::new(ToolHandler::new(
                catalogs,
                Limits::default(),
                store,
            ))),
            tools,
            prompt,
        }
    }

    pub(crate) fn handler(&self, settings: &Settings) -> Option<Arc<ToolHandler>> {
        self.handler
            .as_ref()
            .filter(|_| settings.artifacts == ArtifactsSwitch::On)
            .map(Arc::clone)
    }

    pub(crate) fn tools(&self, settings: &Settings) -> Vec<ArtifactToolInfo> {
        self.handler(settings)
            .map_or_else(Vec::new, |_| self.tools.clone())
    }

    pub(crate) fn prompt(&self, settings: &Settings) -> Option<&str> {
        self.handler(settings).map(|_| self.prompt.as_str())
    }

    pub(crate) fn store(&self) -> Option<Arc<dyn ArtifactStore>> {
        self.handler
            .as_ref()
            .map(|handler| Arc::clone(handler.store()))
    }
}

pub(crate) fn with_tools(response: Response, tools: Vec<ArtifactToolInfo>) -> Response {
    match response {
        Response::Tools(mut catalog) => {
            catalog.artifact_tools = tools;
            Response::Tools(catalog)
        }
        other => other,
    }
}

pub(crate) fn tool_answer(outcome: &ToolOutcome) -> ArtifactToolAnswer {
    ArtifactToolAnswer {
        text: outcome.to_json().to_string(),
        outcome: if outcome.is_ok() {
            ArtifactToolOutcome::Done
        } else {
            ArtifactToolOutcome::Failed
        },
    }
}

pub(crate) fn changed_by(
    tool: &str,
    outcome: &ToolOutcome,
    store: &dyn ArtifactStore,
    chat: Option<AgentRef>,
) -> Option<ArtifactChanged> {
    if tool != CREATE_TOOL && tool != UPDATE_TOOL {
        return None;
    }
    let ToolOutcome::Ok(written) = outcome else {
        return None;
    };
    let artifact_id = written.get(ARTIFACT_ID_FIELD)?.as_str()?;
    let version = written.get(VERSION_FIELD)?.as_u64()?;
    let stored = store.get_version(artifact_id, version).ok().flatten()?;
    Some(ArtifactChanged {
        artifact: ArtifactId::new(artifact_id.to_owned()),
        version,
        title: stored.title,
        chat,
    })
}

pub(crate) fn shown(
    store: &dyn ArtifactStore,
    artifact: &ArtifactId,
    version: Option<u64>,
) -> Answer {
    let missing = || Answer::Failed {
        code: ErrorCode::NotFound,
        message: NO_ARTIFACT.to_owned(),
    };
    let failed = |error: a2ui_llm::StoreError| Answer::Failed {
        code: ErrorCode::Failed,
        message: error.to_string(),
    };
    let read = match version {
        Some(version) => store.get_version(artifact.as_str(), version),
        None => store.get_latest(artifact.as_str()),
    };
    let entry = match read {
        Ok(Some(entry)) => entry,
        Ok(None) => return missing(),
        Err(error) => return failed(error),
    };
    let versions = match store.list_versions(artifact.as_str()) {
        Ok(versions) => versions.iter().map(|listed| listed.version).collect(),
        Err(error) => return failed(error),
    };
    let snapshot = match serde_json::to_value(&entry.snapshot) {
        Ok(snapshot) => snapshot,
        Err(error) => {
            return Answer::Failed {
                code: ErrorCode::Failed,
                message: error.to_string(),
            }
        }
    };
    Answer::Artifact(Box::new(ArtifactShown {
        artifact: artifact.clone(),
        title: entry.title,
        description: entry.description,
        version: entry.version,
        versions,
        snapshot,
    }))
}

#[cfg(test)]
mod tests;
