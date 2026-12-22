mod cancel;
mod chat;
mod client_side;
mod config;
mod connection;
mod content;
mod elicitation;
mod files;
mod ids;
mod lenient;
mod managed;
mod meta;
mod methods;
mod package;
mod paths;
mod permission;
mod prompt;
mod rpc;
mod session;
mod setup;
mod terminals;
mod update;

pub use cancel::CancelRequestNotification;
pub(crate) use chat::one_off::{delete_with, list_with, offers_with, with_agent};
pub(crate) use chat::spawn_acp;
pub use chat::{acp_agent_env, AcpConfig, AcpWanted, MissingSecret, Variables};
pub use client_side::{ClientSide, FileWritten, HostTerminals, OpenBuffers, PermissionAsked};
pub use config::{
    BooleanConfigType, ConfigSelectEntry, ConfigSelectGroup, ConfigSelectOption,
    InitialSessionConfigOption, SessionConfigBoolean, SessionConfigOption, SessionConfigSelect,
    SetSessionConfigOptionRequest, SetSessionConfigOptionResponse, SetSessionConfigValue,
};
pub use connection::{AcpClient, AcpConnection, AcpError, AgentRequest, Pending, Responder};
pub use content::{
    AudioContent, BlobResourceContents, ContentBlock, EmbeddedResource, EmbeddedResourceResource,
    ImageContent, ResourceLink, TextContent, TextResourceContents,
};
pub use elicitation::{
    ArrayProperty, BooleanProperty, CreateElicitationRequest, CreateElicitationResponse,
    ElicitationContentValue, ElicitationMode, ElicitationProperties, ElicitationProperty,
    ElicitationRequestScope, ElicitationSchema, ElicitationSchemaType, ElicitationScope,
    ElicitationSessionScope, EnumOption, IntegerProperty, MultiSelectItems, NumberProperty,
    StringProperty,
};
pub use files::{ReadTextFileRequest, ReadTextFileResponse, WriteTextFileRequest};
pub use ids::{
    AuthMethodId, ConfigOptionId, ModeId, ModelId, PermissionOptionId, SessionId, TerminalId,
    ToolCallId,
};
pub use managed::{install_managed_adapter, managed_adapter_program, managed_adapter_update_due};
pub use package::{acp_package_state, install_acp_package, AcpPackageError};
pub use paths::AgentPaths;
pub use permission::{
    PermissionOption, PermissionOptionKind, RequestPermissionOutcome, RequestPermissionRequest,
    RequestPermissionResponse,
};
pub use prompt::{CancelNotification, PromptRequest, PromptResponse, StopReason};
pub use rpc::{EmptyResponse, ErrorCode, RequestId, RpcError};
pub use session::{
    DeleteSessionRequest, ListSessionsRequest, ListSessionsResponse, SessionInfo,
    SessionOptionsRequest, SessionOptionsResponse, SetSessionTitleRequest, SetSessionTitleResponse,
};
pub use setup::{
    AgentAuthMethod, AgentCapabilities, AuthCapabilities, AuthMethod, AuthenticateRequest,
    BooleanConfigOptionCapabilities, Capability, ClientCapabilities, ClientSessionCapabilities,
    CloseSessionRequest, CompactionCapabilities, ElicitationCapabilities,
    ElicitationFormCapabilities, ElicitationUrlCapabilities, EnvVariable, FileSystemCapabilities,
    HttpHeader, Implementation, InitializeRequest, InitializeResponse, LoadSessionRequest,
    LoadSessionResponse, McpCapabilities, McpServer, ModelInfo, NewSessionRequest,
    NewSessionResponse, NoticeCapabilities, PlanCapabilities, PromptCapabilities, ProtocolVersion,
    RemoteMcpServer, SessionCapabilities, SessionConfigOptionsCapabilities, SessionMode,
    SessionModeState, SessionModelState, SetSessionModeRequest, SetSessionModelRequest,
    StdioMcpServer, SubagentCapabilities, TerminalAuthMethod,
};
pub use terminals::{
    CreateTerminalRequest, CreateTerminalResponse, TerminalExitStatus, TerminalOutputResponse,
    TerminalRequest,
};
pub use update::{
    AvailableCommand, AvailableCommandInput, AvailableCommandsUpdate, ConfigOptionUpdate,
    ContentChunk, CurrentModeUpdate, Diff, Plan, PlanEntry, PlanEntryPriority, PlanEntryStatus,
    SessionCost, SessionNotification, SessionUpdate, ToolCall, ToolCallContent, ToolCallLocation,
    ToolCallStatus, ToolCallUpdate, ToolKind, UsageUpdate,
};
