mod api;
mod automations;
mod catalog;
mod close;
mod kraddies;
mod memory;
mod variants;
mod watch;
mod workspace;

pub use crate::harness_names::{bus_name, preset_by_bus_name, preset_by_display_name};
pub use crate::{AgentInfo, StateReason, TerminalState};
pub use crate::{AgentStatus, Timestamp, WhenWorking};
pub use api::{
    ApiError, ApiInfo, ApiRevision, ApiVersion, ErrorCode, ServedApi, API_MIN_REVISION,
    API_REVISION, API_VERSION,
};
pub use automations::{AutomationInfo, AutomationRunInfo};
pub use catalog::{
    api_catalog, ApiCatalog, Callers, RequestEntry, Stability, DESCRIBE_SINCE, PROMPT_SINCE,
    TARGETS_SINCE,
};
pub use close::{
    CloseOrder, CloseTarget, Closed, ClosedTarget, WorktreeFate, WorktreeLeft, WorktreeOutcome,
};
pub use kraddies::{KraddieInfo, KraddieMemoryInfo, KraddieRunInfo};
pub use memory::{
    memory_hit_limit, DigestInfo, KraddieChatInfo, KraddieRecallInfo, KraddieSharingInfo,
    MemoryEntryInfo, MemoryHitInfo, MemoryTools, RecallView, MAX_MEMORY_HITS,
};
pub use variants::VariantsRequest;
pub use watch::{
    AgentChangeKind, AgentEvent, AgentFilter, AgentSnapshot, AgentSubscription, CoarseState,
    Heartbeat, StreamId,
};
pub use workspace::{ChangeSet, ChangedFile, FilePosition, SessionInfo, WorktreeInfo};

use super::code::{CodeAnswer, CodeRequest};
use super::deprecated::{only_leads_send, Deprecation};
use super::extension_tools::{ExtensionToolAnswer, ToolCatalog};
use super::handle::Caller;
use crate::harness_names as harness_name;
use crate::{
    AgentPreset, AppCommandInfo, CommandOrigin, ModelId, PermissionMode, PromptAsker, PromptForm,
    PromptOutcome, PromptSpec, Resolution, Switch, TargetCompletion, TargetKind, ToolDecision,
    ToolUseId, VariantRun, WhenNobody, WinnerOutcome, ASK_WAIT, DEFAULT_PROMPT_TIMEOUT,
    MAX_PROMPT_TIMEOUT,
};
use crate::{
    ArtifactChange, ArtifactContent, ArtifactFiles, ArtifactId, ArtifactInfo, ArtifactTitle,
    ArtifactVersion,
};
use serde::de::{IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;
use std::time::Duration;

pub const MAX_WAIT: Duration = Duration::from_mins(30);
const BLOCKING_MARGIN: Duration = Duration::from_secs(1);
pub const DEFAULT_DEADLINE: Duration = Duration::from_secs(10);
const SPAWN_DEADLINE: Duration = Duration::from_mins(1);
const CODE_DEADLINE: Duration = Duration::from_mins(2);
const EXTENSION_TOOL_DEADLINE: Duration = Duration::from_mins(2);
const GIT_DEADLINE: Duration = Duration::from_mins(1);
pub const ASKPASS_WAIT: Duration = Duration::from_mins(5);
const REDACTED: &str = "[REDACTED]";
const NOT_THE_LEAD: &str = "Only the session's lead can start, direct or close workers, close \
                            sessions or pick a variant: ask the user in the lead chat";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Request {
    List,
    ListAll,
    Send {
        to: u64,
        body: String,
    },
    Check {
        wait_secs: Option<u64>,
    },
    Wait {
        target: u64,
        timeout_secs: u64,
    },
    Read {
        target: u64,
        lines: usize,
    },
    Hook {
        #[cfg_attr(feature = "ts", ts(as = "String"))]
        #[serde(with = "harness_name::program")]
        harness: AgentPreset,
        event: String,
        tool: Option<String>,
        detail: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resume: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<PermissionMode>,
    },
    Status(AgentStatus),
    Ask {
        tool: String,
        input: Value,
        #[serde(default)]
        suggestions: Vec<Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        call: Option<ToolUseId>,
    },
    Spawn {
        #[cfg_attr(feature = "ts", ts(as = "Option<String>"))]
        #[serde(
            default,
            with = "harness_name::optional_program",
            skip_serializing_if = "Option::is_none"
        )]
        agent: Option<AgentPreset>,
        worktree: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        task: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<ModelId>,
    },
    Code(CodeRequest),
    Askpass {
        prompt: String,
    },
    Tools,
    ExtensionTool {
        name: String,
        arguments: Value,
    },
    Hello,
    Describe {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    Resolve {
        kinds: Vec<TargetKind>,
        queries: Vec<String>,
    },
    Complete {
        kinds: Vec<TargetKind>,
        prefix: String,
    },
    Prompt(PromptRequest),
    AppCommands,
    Do {
        command: String,
        #[serde(default)]
        origin: CommandOrigin,
    },
    Sessions,
    CreateSession {
        name: Option<String>,
        group: Option<String>,
    },
    CloseSession {
        session: u64,
    },
    CreateWorktree {
        name: String,
    },
    OpenFile {
        path: PathBuf,
        position: Option<FilePosition>,
    },
    Changes {
        session: Option<u64>,
    },
    Close(CloseOrder),
    Elsewhere {
        environment: String,
        request: Box<Request>,
    },
    ProposeMove {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        runner: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        task: Option<String>,
    },
    Kraddies,
    RunKraddie {
        name: String,
        prompt: Option<String>,
    },
    Automations,
    RunAutomation {
        name: String,
        prompt: Option<String>,
    },
    SwitchAutomation {
        name: String,
        switch: Switch,
    },
    RememberKraddie {
        name: String,
        text: String,
    },
    KraddieMemory {
        name: String,
    },
    KraddieRecall {
        name: String,
        #[serde(default, skip_serializing_if = "RecallView::is_list")]
        view: RecallView,
    },
    NewKraddieChat {
        name: String,
    },
    ShareKraddieMemory {
        reader: String,
        from: String,
        switch: Switch,
    },
    MemorySearch {
        query: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<usize>,
    },
    MemoryRead {
        id: String,
    },
    CreateArtifact {
        title: ArtifactTitle,
        files: ArtifactFiles,
    },
    UpdateArtifact(ArtifactChange),
    ReadArtifact {
        artifact: ArtifactId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version: Option<ArtifactVersion>,
    },
    RunVariants(VariantsRequest),
    Variants {
        run: Option<u64>,
    },
    PickVariant {
        run: u64,
        variant: u32,
        outcome: WinnerOutcome,
        confirmed: bool,
    },
    #[serde(alias = "subscribe_agents")]
    SubscribeAgents(AgentSubscription),
}

impl Request {
    #[must_use]
    pub fn deadline(&self) -> Duration {
        match self {
            Self::Check {
                wait_secs: Some(secs),
            }
            | Self::Wait {
                timeout_secs: secs, ..
            } => Duration::from_secs(*secs).min(MAX_WAIT) + BLOCKING_MARGIN,
            Self::Ask { .. } => ASK_WAIT + BLOCKING_MARGIN,
            Self::Prompt(asked) => {
                Duration::from_secs(asked.timeout_secs).min(MAX_PROMPT_TIMEOUT) + BLOCKING_MARGIN
            }
            Self::List
            | Self::ListAll
            | Self::Send { .. }
            | Self::Check { wait_secs: None }
            | Self::Read { .. }
            | Self::Hook { .. }
            | Self::Status(_)
            | Self::Tools
            | Self::Hello
            | Self::Describe { .. }
            | Self::AppCommands
            | Self::Do { .. }
            | Self::Resolve { .. }
            | Self::Complete { .. }
            | Self::Sessions
            | Self::CreateSession { .. }
            | Self::CloseSession { .. }
            | Self::OpenFile { .. }
            | Self::ProposeMove { .. }
            | Self::Kraddies
            | Self::RunKraddie { .. }
            | Self::Automations
            | Self::RunAutomation { .. }
            | Self::SwitchAutomation { .. }
            | Self::RememberKraddie { .. }
            | Self::KraddieMemory { .. }
            | Self::KraddieRecall { .. }
            | Self::NewKraddieChat { .. }
            | Self::ShareKraddieMemory { .. }
            | Self::MemorySearch { .. }
            | Self::MemoryRead { .. }
            | Self::CreateArtifact { .. }
            | Self::UpdateArtifact(_)
            | Self::ReadArtifact { .. }
            | Self::Variants { .. }
            | Self::SubscribeAgents(_) => DEFAULT_DEADLINE,
            Self::CreateWorktree { .. }
            | Self::Changes { .. }
            | Self::Close(_)
            | Self::PickVariant { .. } => GIT_DEADLINE,
            Self::Spawn { .. } | Self::RunVariants(_) => SPAWN_DEADLINE,
            Self::Elsewhere { request, .. } => request.deadline(),
            Self::Code(_) => CODE_DEADLINE,
            Self::ExtensionTool { .. } => EXTENSION_TOOL_DEADLINE,
            Self::Askpass { .. } => ASKPASS_WAIT + BLOCKING_MARGIN,
        }
    }

    #[must_use]
    pub const fn directs_workers(&self) -> bool {
        matches!(
            self,
            Self::Spawn { .. }
                | Self::Send { .. }
                | Self::Close(_)
                | Self::CloseSession { .. }
                | Self::PickVariant { .. }
        )
    }

    #[must_use]
    pub const fn followed_terminal(&self) -> Option<u64> {
        match self {
            Self::Read { target, .. } | Self::Wait { target, .. } => Some(*target),
            _ => None,
        }
    }
}

#[must_use]
pub fn lead_refusal(from: &Caller, request: &Request) -> Option<Response> {
    let is_lead = matches!(from, Caller::Lead(_));
    if is_lead || !request.directs_workers() {
        return None;
    }
    Some(match request {
        Request::Send { .. } => only_leads_send(),
        _ => Response::Error(ApiError::new(ErrorCode::Forbidden, NOT_THE_LEAD)),
    })
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct PromptAnswer(String);

impl PromptAnswer {
    #[must_use]
    pub const fn new(text: String) -> Self {
        Self(text)
    }

    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn into_text(self) -> String {
        self.0
    }
}

impl fmt::Debug for PromptAnswer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(REDACTED)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(rename = "AgentsMessage"))]
pub struct Message {
    pub id: u64,
    pub from: u64,
    pub from_title: String,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deprecated: Option<Deprecation>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Response {
    Agents(Vec<AgentInfo>),
    Sent {
        id: u64,
    },
    Messages(Vec<Message>),
    Settled {
        target: u64,
        state: TerminalState,
    },
    TimedOut,
    Screen(String),
    Noted,
    Spawned {
        terminal: u64,
    },
    Submitted {
        terminal: u64,
    },
    Decided(ToolDecision),
    Code(CodeAnswer),
    Tools(ToolCatalog),
    ExtensionTool(ExtensionToolAnswer),
    Answered(Option<PromptAnswer>),
    Hello(ApiInfo),
    Catalog(Box<ApiCatalog>),
    Resolved(Vec<ResolvedQuery>),
    Prompted(PromptOutcome),
    AppCommands(Vec<AppCommandInfo>),
    Performed {
        command: String,
    },
    Completions(Vec<TargetCompletion>),
    Sessions(Vec<SessionInfo>),
    SessionCreated {
        session: u64,
    },
    SessionClosed {
        session: u64,
    },
    WorktreeCreated(Box<WorktreeInfo>),
    Opened {
        path: PathBuf,
    },
    Changes(Box<ChangeSet>),
    Closed(Vec<Closed>),
    Kraddies(Vec<KraddieInfo>),
    KraddieStarted(KraddieRunInfo),
    Automations(Vec<AutomationInfo>),
    AutomationStarted(AutomationRunInfo),
    AutomationSwitched(Box<AutomationInfo>),
    KraddieMemory(KraddieMemoryInfo),
    KraddieRecall(Box<KraddieRecallInfo>),
    KraddieChatOpened(KraddieChatInfo),
    KraddieShared(KraddieSharingInfo),
    MemoryHits(Vec<MemoryHitInfo>),
    MemoryEntry(Box<MemoryEntryInfo>),
    ArtifactSaved(ArtifactInfo),
    Artifact(Box<ArtifactContent>),
    VariantsStarted {
        run: u64,
    },
    Variants(Vec<VariantRun>),
    VariantPicked {
        run: u64,
        variant: u32,
    },
    AgentSnapshot(Box<AgentSnapshot>),
    AgentEvent(Box<AgentEvent>),
    Heartbeat(Heartbeat),
    Error(ApiError),
    #[serde(skip)]
    Unknown,
}

struct ResponseKinds(usize);

impl<'de> Deserialize<'de> for ResponseKinds {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(KindCounter)
    }
}

struct KindCounter;

impl<'de> Visitor<'de> for KindCounter {
    type Value = ResponseKinds;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a response kind or an object with one response kind")
    }

    fn visit_str<E: serde::de::Error>(self, kind: &str) -> Result<Self::Value, E> {
        Ok(ResponseKinds(usize::from(!kind.is_empty())))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<Self::Value, A::Error> {
        let mut kinds = 0;
        while fields.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {
            kinds += 1;
        }
        Ok(ResponseKinds(kinds))
    }
}

impl FromStr for Response {
    type Err = serde_json::Error;

    fn from_str(line: &str) -> Result<Self, Self::Err> {
        serde_json::from_str(line).or_else(|error| {
            serde_json::from_str::<ResponseKinds>(line)
                .ok()
                .filter(|kinds| kinds.0 == 1)
                .map(|_| Self::Unknown)
                .ok_or(error)
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PromptRequest {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(flatten)]
    pub form: PromptForm,
    #[serde(default = "default_prompt_secs")]
    pub timeout_secs: u64,
    #[serde(default)]
    pub when_nobody: WhenNobody,
}

const fn default_prompt_secs() -> u64 {
    DEFAULT_PROMPT_TIMEOUT.as_secs()
}

impl PromptRequest {
    #[must_use]
    pub fn asked_by(self, asker: PromptAsker) -> PromptSpec {
        PromptSpec {
            title: self.title,
            detail: self.detail,
            form: self.form,
            timeout_secs: self.timeout_secs,
            when_nobody: self.when_nobody,
            asker,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ResolvedQuery {
    pub query: String,
    #[serde(flatten)]
    pub resolution: Resolution,
}

impl Response {
    #[must_use]
    pub fn error(code: ErrorCode, message: impl Into<String>) -> Self {
        Self::Error(ApiError::new(code, message))
    }
}
