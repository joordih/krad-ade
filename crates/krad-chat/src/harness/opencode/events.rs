use krad_domain::{
    line_diff, ChatEvent, FileEdit, LimitAlert, LimitStatus, ModelId, PermissionMode,
    ReportedUsage, TokenUsage, ToolCall, ToolKind, ToolUseId, UsageReport, UsdCost,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::time::SystemTime;

use super::ask::{form_ask, permission_ask, FormInfo};
use super::tools::{harness_tool, PLAN_AGENT};
use crate::content::checklist::todos;
use crate::content::streamed::StreamedText;
use crate::harness::claude::parse::tool_summary;
use crate::live::control::LiveEvent;

const EDIT_TOOL: &str = "edit";
const WRITE_TOOL: &str = "write";
const PATH_KEY: &str = "path";
const OLD_KEY: &str = "oldString";
const NEW_KEY: &str = "newString";
const CONTENT_KEY: &str = "content";
const UNKNOWN_FAILURE: &str = "opencode reported an error";
const TOO_MANY_REQUESTS: u16 = 429;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Session {
    #[serde(rename = "sessionID")]
    pub(crate) session_id: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Created {
    #[serde(rename = "sessionID")]
    session_id: String,
    #[serde(rename = "parentID")]
    parent_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Ended {
    #[serde(rename = "sessionID")]
    session_id: String,
    #[serde(default)]
    text: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Piece {
    #[serde(rename = "sessionID")]
    session_id: String,
    #[serde(default)]
    delta: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ToolStarted {
    #[serde(rename = "sessionID")]
    session_id: String,
    id: String,
    name: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ToolCalled {
    #[serde(rename = "sessionID")]
    session_id: String,
    id: String,
    #[serde(default)]
    input: Value,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub(crate) struct ModelRef {
    #[serde(rename = "providerID")]
    pub(crate) provider_id: String,
    pub(crate) id: String,
}

pub(super) const MODEL_SEPARATOR: char = '/';

pub(super) fn model_selector(provider_id: &str, id: &str) -> String {
    format!("{provider_id}{MODEL_SEPARATOR}{id}")
}

impl ModelRef {
    pub(crate) fn selector(&self) -> String {
        model_selector(&self.provider_id, &self.id)
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct StepStarted {
    #[serde(rename = "sessionID")]
    session_id: String,
    model: Option<ModelRef>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub(crate) struct Cache {
    #[serde(default)]
    read: u64,
    #[serde(default)]
    write: u64,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub(crate) struct Tokens {
    #[serde(default)]
    input: u64,
    #[serde(default)]
    output: u64,
    #[serde(default)]
    reasoning: u64,
    #[serde(default)]
    cache: Cache,
}

impl Tokens {
    const fn context(self) -> u64 {
        self.input + self.cache.read + self.cache.write
    }
}

impl From<Tokens> for TokenUsage {
    fn from(tokens: Tokens) -> Self {
        Self {
            input: tokens.input,
            output: tokens.output.saturating_add(tokens.reasoning),
            cache_read: tokens.cache.read,
            cache_write: tokens.cache.write,
        }
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct StepEnded {
    #[serde(rename = "sessionID")]
    session_id: String,
    tokens: Option<Tokens>,
    cost: Option<f64>,
}

impl StepEnded {
    fn spent(&self, model: Option<&str>) -> Option<LiveEvent> {
        let tokens = self.tokens?;
        Some(LiveEvent::Spent(UsageReport::Added(ReportedUsage {
            tokens: tokens.into(),
            cost: self
                .cost
                .and_then(|cost| UsdCost::try_from(cost).ok())
                .filter(|cost| !cost.is_zero()),
            model: model.and_then(ModelId::parse),
        })))
    }
}

#[derive(Debug, Default, Deserialize)]
pub(crate) struct Failure {
    message: Option<String>,
    #[serde(default)]
    status: Option<u16>,
}

impl Failure {
    fn events(&self, now: SystemTime) -> Vec<LiveEvent> {
        let limit = (self.status == Some(TOO_MANY_REQUESTS)).then_some(LiveEvent::Limit(Some(
            LimitAlert {
                status: LimitStatus::Reached,
                resets_at: None,
                heard_at: now,
            },
        )));
        let message = self
            .message
            .clone()
            .unwrap_or_else(|| UNKNOWN_FAILURE.to_owned());
        limit
            .into_iter()
            .chain([LiveEvent::Chat(ChatEvent::Error(message))])
            .collect()
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct Failed {
    #[serde(rename = "sessionID")]
    session_id: String,
    #[serde(default)]
    error: Failure,
}

#[derive(Debug, Deserialize)]
pub(crate) struct AgentSelected {
    #[serde(rename = "sessionID")]
    session_id: String,
    agent: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PermissionAsked {
    pub(crate) id: String,
    #[serde(rename = "sessionID")]
    pub(crate) session_id: String,
    pub(crate) action: String,
    #[serde(default)]
    pub(crate) resources: Vec<String>,
    #[serde(default)]
    pub(crate) save: Vec<String>,
    pub(crate) message: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct FormCreated {
    pub(crate) form: FormInfo,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", content = "data")]
pub(crate) enum ServerEvent {
    #[serde(rename = "session.created")]
    Created(Created),
    #[serde(rename = "session.text.started")]
    TextStarted(Session),
    #[serde(rename = "session.text.delta")]
    TextDelta(Piece),
    #[serde(rename = "session.text.ended")]
    Text(Ended),
    #[serde(rename = "session.reasoning.ended")]
    Reasoning(Ended),
    #[serde(rename = "session.tool.input.started")]
    ToolStarted(ToolStarted),
    #[serde(rename = "session.tool.called")]
    ToolCalled(ToolCalled),
    #[serde(rename = "session.step.started")]
    StepStarted(StepStarted),
    #[serde(rename = "session.step.ended")]
    StepEnded(StepEnded),
    #[serde(rename = "session.execution.started")]
    Started(Session),
    #[serde(rename = "session.execution.succeeded")]
    Succeeded(Session),
    #[serde(rename = "session.execution.interrupted")]
    Interrupted(Session),
    #[serde(rename = "session.execution.failed")]
    Failed(Failed),
    #[serde(rename = "session.agent.selected")]
    AgentSelected(AgentSelected),
    #[serde(rename = "permission.asked")]
    PermissionAsked(PermissionAsked),
    #[serde(rename = "form.created")]
    FormCreated(FormCreated),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type")]
pub(crate) enum CatalogChange {
    #[serde(rename = "model.updated")]
    Models,
    #[serde(rename = "provider.updated")]
    Providers,
}

impl ServerEvent {
    pub(crate) fn session(&self) -> &str {
        match self {
            Self::Created(created) => &created.session_id,
            Self::Text(ended) | Self::Reasoning(ended) => &ended.session_id,
            Self::ToolStarted(started) => &started.session_id,
            Self::ToolCalled(called) => &called.session_id,
            Self::StepStarted(step) => &step.session_id,
            Self::StepEnded(step) => &step.session_id,
            Self::TextDelta(piece) => &piece.session_id,
            Self::TextStarted(session)
            | Self::Started(session)
            | Self::Succeeded(session)
            | Self::Interrupted(session) => &session.session_id,
            Self::Failed(failed) => &failed.session_id,
            Self::AgentSelected(selected) => &selected.session_id,
            Self::PermissionAsked(asked) => &asked.session_id,
            Self::FormCreated(created) => &created.form.session_id,
        }
    }

    pub(crate) fn parent(&self) -> Option<(&str, &str)> {
        match self {
            Self::Created(Created {
                session_id,
                parent_id: Some(parent),
            }) => Some((session_id, parent)),
            _ => None,
        }
    }
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

pub(crate) fn opencode_edit(tool: &str, input: &Value) -> Option<FileEdit> {
    let path = input.get(PATH_KEY).and_then(Value::as_str)?.to_owned();
    let lines = match tool {
        EDIT_TOOL => line_diff(text(input, OLD_KEY), text(input, NEW_KEY)),
        WRITE_TOOL => line_diff("", text(input, CONTENT_KEY)),
        _ => return None,
    };
    (!lines.is_empty()).then_some(FileEdit { path, lines })
}

pub(crate) fn tool_call(id: &str, tool: &str, input: &Value) -> ToolCall {
    let (name, kind) = harness_tool(tool);
    ToolCall {
        id: Some(ToolUseId::from(id)),
        name: name.to_owned(),
        kind,
        summary: tool_summary(Some(input)),
        edits: opencode_edit(tool, input).into_iter().collect(),
    }
}

#[derive(Debug, Default)]
pub(crate) struct Translator {
    tools: HashMap<String, String>,
    windows: HashMap<String, u64>,
    model: Option<String>,
    streamed: StreamedText,
    pub(crate) mode: Option<PermissionMode>,
}

impl Translator {
    pub(crate) fn new(windows: HashMap<String, u64>, mode: Option<PermissionMode>) -> Self {
        Self {
            tools: HashMap::new(),
            windows,
            model: None,
            streamed: StreamedText::default(),
            mode,
        }
    }

    pub(crate) fn translate(&mut self, event: &ServerEvent, nested: bool) -> Vec<LiveEvent> {
        match event {
            ServerEvent::PermissionAsked(asked) => {
                vec![LiveEvent::Ask(Box::new(permission_ask(asked)))]
            }
            ServerEvent::FormCreated(created) => form_ask(&created.form)
                .map(|ask| LiveEvent::Ask(Box::new(ask)))
                .into_iter()
                .collect(),
            _ if nested => Vec::new(),
            ServerEvent::TextStarted(_) => {
                self.streamed.begin();
                Vec::new()
            }
            ServerEvent::TextDelta(piece) => self
                .streamed
                .piece(&piece.delta)
                .map(LiveEvent::Chat)
                .into_iter()
                .collect(),
            ServerEvent::Text(ended) => self
                .streamed
                .finish(&ended.text)
                .map(LiveEvent::Chat)
                .into_iter()
                .collect(),
            ServerEvent::Reasoning(ended) if !ended.text.trim().is_empty() => {
                vec![LiveEvent::Chat(ChatEvent::Thinking(
                    ended.text.trim().to_owned(),
                ))]
            }
            ServerEvent::ToolStarted(started) => {
                self.tools.insert(started.id.clone(), started.name.clone());
                Vec::new()
            }
            ServerEvent::ToolCalled(called) => {
                let tool = self.tools.get(&called.id).map_or("", String::as_str);
                let call = tool_call(&called.id, tool, &called.input);
                let checklist = (call.kind == ToolKind::Checklist)
                    .then(|| todos(&called.input))
                    .flatten()
                    .map(ChatEvent::Checklist);
                std::iter::once(ChatEvent::Tool(call))
                    .chain(checklist)
                    .map(LiveEvent::Chat)
                    .collect()
            }
            ServerEvent::StepStarted(StepStarted {
                model: Some(model), ..
            }) => {
                let selector = model.selector();
                let window = self.windows.get(&selector).copied();
                self.model = Some(selector.clone());
                std::iter::once(ChatEvent::Model(selector))
                    .chain(window.map(ChatEvent::ContextWindow))
                    .map(LiveEvent::Chat)
                    .collect()
            }
            ServerEvent::StepEnded(step) => step
                .tokens
                .map(|tokens| LiveEvent::Chat(ChatEvent::ContextTokens(tokens.context())))
                .into_iter()
                .chain(step.spent(self.model.as_deref()))
                .collect(),
            ServerEvent::Succeeded(_) | ServerEvent::Interrupted(_) => {
                vec![LiveEvent::Chat(ChatEvent::Done)]
            }
            ServerEvent::Failed(failed) => failed.error.events(SystemTime::now()),
            ServerEvent::AgentSelected(selected) => {
                let planning = selected.agent == PLAN_AGENT;
                let mode = match self.mode {
                    _ if planning => PermissionMode::Plan,
                    Some(PermissionMode::Plan) | None => PermissionMode::Manual,
                    Some(mode) => mode,
                };
                self.mode = Some(mode);
                vec![LiveEvent::Chat(ChatEvent::PermissionMode(mode))]
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
