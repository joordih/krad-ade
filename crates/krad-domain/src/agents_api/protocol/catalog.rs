mod samples;

use serde::{Deserialize, Serialize};

use super::{ApiRevision, ApiVersion, Request, API_MIN_REVISION, API_REVISION, API_VERSION};

const FIRST: ApiRevision = ApiRevision(1);
pub const DESCRIBE_SINCE: ApiRevision = ApiRevision(3);
pub const TARGETS_SINCE: ApiRevision = ApiRevision(4);
pub const PROMPT_SINCE: ApiRevision = ApiRevision(5);
pub const APP_COMMANDS_SINCE: ApiRevision = ApiRevision(6);
pub const ELSEWHERE_SINCE: ApiRevision = ApiRevision(7);
pub const ARTIFACTS_SINCE: ApiRevision = ApiRevision(8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Callers {
    Everyone,
    Terminals,
    Leads,
    AppGit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Stability {
    Stable,
    Integration,
    Deprecated,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RequestEntry {
    pub name: String,
    pub summary: String,
    pub callers: Callers,
    pub lead_only: bool,
    pub deadline_secs: u64,
    pub stability: Stability,
    pub since: ApiRevision,
    pub example: Request,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ApiCatalog {
    pub api_version: ApiVersion,
    pub revision: ApiRevision,
    pub min_revision: ApiRevision,
    pub requests: Vec<RequestEntry>,
}

impl Request {
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::List => "List",
            Self::ListAll => "ListAll",
            Self::Send { .. } => "Send",
            Self::Check { .. } => "Check",
            Self::Wait { .. } => "Wait",
            Self::Read { .. } => "Read",
            Self::Hook { .. } => "Hook",
            Self::Status(_) => "Status",
            Self::Ask { .. } => "Ask",
            Self::Spawn { .. } => "Spawn",
            Self::Code(_) => "Code",
            Self::Askpass { .. } => "Askpass",
            Self::Tools => "Tools",
            Self::ExtensionTool { .. } => "ExtensionTool",
            Self::Hello => "Hello",
            Self::Describe { .. } => "Describe",
            Self::Resolve { .. } => "Resolve",
            Self::Complete { .. } => "Complete",
            Self::Prompt(_) => "Prompt",
            Self::AppCommands => "AppCommands",
            Self::Do { .. } => "Do",
            Self::Sessions => "Sessions",
            Self::CreateSession { .. } => "CreateSession",
            Self::CloseSession { .. } => "CloseSession",
            Self::CreateWorktree { .. } => "CreateWorktree",
            Self::OpenFile { .. } => "OpenFile",
            Self::Changes { .. } => "Changes",
            Self::Close(_) => "Close",
            Self::Elsewhere { .. } => "Elsewhere",
            Self::ProposeMove { .. } => "ProposeMove",
            Self::Kraddies => "Kraddies",
            Self::RunKraddie { .. } => "RunKraddie",
            Self::Automations => "Automations",
            Self::RunAutomation { .. } => "RunAutomation",
            Self::SwitchAutomation { .. } => "SwitchAutomation",
            Self::RememberKraddie { .. } => "RememberKraddie",
            Self::KraddieMemory { .. } => "KraddieMemory",
            Self::KraddieRecall { .. } => "KraddieRecall",
            Self::NewKraddieChat { .. } => "NewKraddieChat",
            Self::ShareKraddieMemory { .. } => "ShareKraddieMemory",
            Self::MemorySearch { .. } => "MemorySearch",
            Self::MemoryRead { .. } => "MemoryRead",
            Self::CreateArtifact { .. } => "CreateArtifact",
            Self::UpdateArtifact(_) => "UpdateArtifact",
            Self::ReadArtifact { .. } => "ReadArtifact",
            Self::RunVariants(_) => "RunVariants",
            Self::Variants { .. } => "Variants",
            Self::PickVariant { .. } => "PickVariant",
            Self::SubscribeAgents(_) => "SubscribeAgents",
        }
    }

    const fn summary(&self) -> &'static str {
        match self {
            Self::List => "The agents of the caller's environment, or of every environment for a program outside the app.",
            Self::ListAll => "List, plus the Workers that were closed.",
            Self::Send { .. } => "Types a message into one of the lead's Workers, reopening a closed one.",
            Self::Check { .. } => "Deprecated: the mailbox is gone; answers one deprecation notice.",
            Self::Wait { .. } => "Blocks until a terminal stops working and answers its settled state.",
            Self::Read { .. } => "The last lines of a terminal's screen or a chat's conversation.",
            Self::Hook { .. } => "A harness hook reported by `krad hook`; it sets the agent state.",
            Self::Status(_) => "A harness status line reported by `krad statusline`.",
            Self::Ask { .. } => "A permission or question a terminal harness holds for the user.",
            Self::Spawn { .. } => "Starts a Worker as a chat in a session of its own.",
            Self::Code(_) => "Code intelligence from the group's language servers.",
            Self::Askpass { .. } => "A git credential prompt from the app's own askpass.",
            Self::Tools => "The tools of the app's code tools and trusted extensions.",
            Self::ExtensionTool { .. } => "Runs one tool of a trusted extension.",
            Self::Hello => "The API version, revision, build and process the app serves.",
            Self::Describe { .. } => "This catalog: every request with its callers, deadline, stability and an example.",
            Self::Resolve { .. } => "Turns ids, labels and @positions into targets of the kinds asked, or their candidates when ambiguous.",
            Self::Complete { .. } => "The labels, @positions and ids of targets that start with a prefix.",
            Self::Prompt(_) => "Asks the user through any connected client and waits for the first answer or how the prompt ended.",
            Self::AppCommands => "The app commands the connected windows offer: palette rows, shortcuts and view toggles.",
            Self::Do { .. } => "Runs an app command in the window that has focus, as if from its palette.",
            Self::Sessions => "The sessions of the caller's environment.",
            Self::CreateSession { .. } => "Opens a session in the caller's group, or the group named.",
            Self::CloseSession { .. } => "Closes a session of the lead's group and the Workers it holds.",
            Self::CreateWorktree { .. } => "A git worktree of the group's repository on a new branch, opened as a group.",
            Self::OpenFile { .. } => "Opens a file of the caller's group in the app's editor.",
            Self::Changes { .. } => "The git changes of a session's group with the patch against HEAD.",
            Self::Close(_) => "Closes the lead's Workers or a session, keeping or removing clean worktrees.",
            Self::Elsewhere { .. } => "Spawn, List, Wait, Read, Send or Close for the subagents a chat on this computer has in another environment.",
            Self::ProposeMove { .. } => "Asks the user to move the caller's session to a cloud runner; it moves only if they agree.",
            Self::Kraddies => "The user's Kraddies.",
            Self::RunKraddie { .. } => "Wakes a Kraddie to run its manual automation, or its first one.",
            Self::Automations => "The automations of every Kraddie.",
            Self::RunAutomation { .. } => "Runs an automation now, with an optional prompt.",
            Self::SwitchAutomation { .. } => "Switches an automation on or off.",
            Self::RememberKraddie { .. } => "Hands a Kraddie a keepsake.",
            Self::KraddieMemory { .. } => "The keepsakes a Kraddie carries.",
            Self::KraddieRecall { .. } => "A Kraddie's keepsakes, digests and the Kraddies it reads.",
            Self::NewKraddieChat { .. } => "Opens a new chat that belongs to a Kraddie.",
            Self::ShareKraddieMemory { .. } => "Lets one Kraddie read another's memory, or stops it.",
            Self::MemorySearch { .. } => "Searches the memory the caller may read.",
            Self::MemoryRead { .. } => "Reads one memory entry in full.",
            Self::CreateArtifact { .. } => "Creates a small web page the user opens beside the calling chat.",
            Self::UpdateArtifact(_) => "Saves a new version of an artifact of the calling chat; files it leaves out stay as they were.",
            Self::ReadArtifact { .. } => "Reads the files of an artifact of the calling chat, the latest version unless one is named.",
            Self::RunVariants(_) => "Gives one task to two to four variants, each in a worktree of its own.",
            Self::Variants { .. } => "The variant runs of the group, or the run named.",
            Self::PickVariant { .. } => "Keeps a variant run's winner and discards the others.",
            Self::SubscribeAgents(_) => "A stream of agent events, starting from a snapshot.",
        }
    }

    const fn callers(&self) -> Callers {
        match self {
            Self::List
            | Self::ListAll
            | Self::Hello
            | Self::Describe { .. }
            | Self::Resolve { .. }
            | Self::Complete { .. }
            | Self::SubscribeAgents(_) => Callers::Everyone,
            Self::Askpass { .. } => Callers::AppGit,
            request if request.directs_workers() => Callers::Leads,
            _ => Callers::Terminals,
        }
    }

    const fn stability(&self) -> Stability {
        match self {
            Self::Check { .. } => Stability::Deprecated,
            Self::Hook { .. }
            | Self::Status(_)
            | Self::Ask { .. }
            | Self::Askpass { .. }
            | Self::Code(_)
            | Self::Tools
            | Self::ExtensionTool { .. }
            | Self::Variants { .. } => Stability::Integration,
            _ => Stability::Stable,
        }
    }

    const fn since(&self) -> ApiRevision {
        match self {
            Self::Describe { .. } => DESCRIBE_SINCE,
            Self::Resolve { .. } | Self::Complete { .. } => TARGETS_SINCE,
            Self::Prompt(_) => PROMPT_SINCE,
            Self::AppCommands | Self::Do { .. } => APP_COMMANDS_SINCE,
            Self::Elsewhere { .. } | Self::ProposeMove { .. } => ELSEWHERE_SINCE,
            Self::CreateArtifact { .. } | Self::UpdateArtifact(_) | Self::ReadArtifact { .. } => {
                ARTIFACTS_SINCE
            }
            _ => FIRST,
        }
    }

    #[must_use]
    pub fn catalog_entry(self) -> RequestEntry {
        RequestEntry {
            name: self.name().to_owned(),
            summary: self.summary().to_owned(),
            callers: self.callers(),
            lead_only: self.directs_workers(),
            deadline_secs: self.deadline().as_secs(),
            stability: self.stability(),
            since: self.since(),
            example: self,
        }
    }
}

#[must_use]
pub fn api_catalog(name: Option<&str>) -> ApiCatalog {
    ApiCatalog {
        api_version: API_VERSION,
        revision: API_REVISION,
        min_revision: API_MIN_REVISION,
        requests: samples::all()
            .into_iter()
            .filter(|sample| name.is_none_or(|name| sample.name().eq_ignore_ascii_case(name)))
            .map(Request::catalog_entry)
            .collect(),
    }
}

#[cfg(test)]
mod tests;
