mod app_events;
mod attention;
mod bus;
mod chats;
mod clock;
mod cloud;
mod environments;
mod files;
mod handle;
mod harnesses;
mod hosts;
mod input;
mod jobs;
mod kraddies;
mod replies;
mod repo;
mod runtime;
pub use runtime::{TeamEvent, TeamRequest, TeamRole};
mod settings;
mod subscribers;
mod terminals;
mod variants;
mod workers;

pub use crate::cloud::runners::{LineStop, OwnRunner, RunnerLine, RunnerLineError, OWN_RUNNER};
pub use crate::harnesses::adapters::kept_package;
pub use crate::harnesses::launches::{
    cli_name, local_caller_vars, AgentRole, BUS_HINT, CHAT_HINT, LEAD_HINT, TOOLS_HINT,
};
pub use crate::harnesses::mcp::{
    code_tools_server, mcp_servers, read_project_mcp, trust_of, trusted_servers, with_secrets,
    McpLaunch, McpTrust,
};
pub use crate::repo::code_hosts::{
    gitlab_token_saver, origin_repo, repo_of_remote, HostClient, HostError, HostLogin, HostRepo,
};
pub use crate::terminals::typist::paste_bytes;
pub use app_events::EventsSetup;
pub use bus::{closed_worker_infos, BusAccess, BusReply, BusSetup, Delegated, DelegationReceiver};
pub use chats::{
    runs_in_runtime, ChatBrief, ChatHandoff, ChatLaunch, ChatPlace, ChatRole, ChatStart,
    PreparedLaunch,
};
pub use clock::{ManualClock, RuntimeClock};
pub use cloud::{new_nonce, node_process_id};
pub use environments::{layout_opening_state, EnvironmentsSetup};
pub use handle::{EventReceiver, Pending, RuntimeHandle, RuntimeStopped, WaitError, STOP_WAIT};
pub use hosts::{bundled_cli, remote_caller_vars, HostTools};
pub use krad_session::{login_shell_env, KeyModifiers};
pub use kraddies::{Clock, KraddiesSetup};
pub use runtime::{ArchiveAction, ArchiveChange, CloseMode, Runtime, RuntimeSetup};
pub use settings::SettingsSetup;
pub use terminals::{
    remote_terminal, remote_terminal_opener, HostShell, OutputTap, ShownImage, TerminalAction,
    TerminalFrame, TerminalLaunch, TerminalPlace, TerminalStatus, TerminalSurface, TerminalTail,
    TerminalView, TerminalWatch, WatchId,
};
pub use workers::{closed_target, refusal_error, removal_outcome};
