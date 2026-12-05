mod askpass;
mod cli;
mod client;
mod code;
mod delivery;
mod discovery;
mod env;
mod error;
mod extension_tools;
mod feed;
mod handle;
mod hook;
mod host_verbs;
mod integration;
mod mcp;
mod offline;
mod protocol;
mod server;
mod statusline;
mod token;
mod toolchains;
mod webhook;

pub use askpass::ASKPASS_VERB;
pub use cli::{run_cli, run_invoked, run_process, CLI_NAME};
pub use client::{call, watch};
pub use code::{CodeAnswer, CodeError, CodeLine, CodePosition, CodeRequest, CodeTool};
pub use discovery::{liveness, ApiDiscovery, ApiFile, Liveness, API_FILE_NAME};
pub use env::{
    endpoint_file_env, guide, member_token, orchestrator_guide, terminal_env, token_file_env,
    CliPlace, CLI_PROGRAM, ENV_ENDPOINT, ENV_ENDPOINT_FILE, ENV_TERMINAL, ENV_TOKEN,
    ENV_TOKEN_FILE,
};
pub use error::{AgentsError, HandleError};
pub use extension_tools::{
    extension_tool_name, is_extension_tool, ExtensionToolAnswer, ExtensionToolEffect,
    ExtensionToolInfo, ExtensionToolOutcome, ToolCatalog, EXTENSION_TOOL_PREFIX,
};
pub use feed::{AgentFeed, AgentKey, EVENT_RING_CAPACITY, SUBSCRIBER_QUEUE};
pub use handle::{Caller, LeadHandle, TerminalHandle};
pub use offline::{queued_events, runner_record, QueuedEvent};
pub use protocol::{
    api_catalog, check_answer, current_api_info, lead_refusal, memory_hit_limit, AgentChangeKind,
    AgentEvent, AgentFilter, AgentInfo, AgentSnapshot, AgentStatus, AgentSubscription, ApiCatalog,
    ApiError, ApiInfo, ApiRevision, ApiVersion, AutomationInfo, AutomationRunInfo, BusToken,
    ChangeSet, ChangedFile, CloseOrder, CloseTarget, Closed, ClosedTarget, CoarseState,
    Deprecation, DigestInfo, Envelope, ErrorCode, FilePosition, Heartbeat, KraddieChatInfo,
    KraddieInfo, KraddieMemoryInfo, KraddieRecallInfo, KraddieRunInfo, KraddieSharingInfo,
    MemoryEntryInfo, MemoryHitInfo, MemoryTools, Message, PromptAnswer, PromptRequest, RecallView,
    Request, Response, SessionInfo, StateReason, StreamId, TerminalState, Timestamp,
    VariantsRequest, WhenWorking, WorktreeFate, WorktreeInfo, WorktreeLeft, WorktreeOutcome,
    API_MIN_REVISION, API_REVISION, API_VERSION, ASKPASS_WAIT, CHECK_DEPRECATED,
    MAILBOX_REMOVED_IN, MAX_WAIT,
};
pub use server::{serve, Endpoint, Incoming, RequestSink, SinkClosed, HEARTBEAT_INTERVAL};
pub use token::new_token;
pub use webhook::signature::signature_header as webhook_signature;
pub use webhook::{webhook_request, WebhookPostError, WebhookRequest};
