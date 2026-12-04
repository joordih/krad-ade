use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::{AGENTS_DIR, CLAUDE_DIR, SKILLS_DIR, SKILL_FILE};

pub const INTEGRATION_SKILL: &str = "krad";
pub const INTEGRATION_VERSION: u32 = 1;
pub const INTEGRATION_MARKER: &str =
    "<!-- Installed by \"krad integration setup\". Remove it with \"krad integration remove\". -->";
const SKILL_DESCRIPTION: &str = "Coordinate with the other agents of Krad ADE through the krad \
     CLI: list, wait for and read agents, start and direct workers as a session's lead, sessions, \
     worktrees, changes, Kraddies and variants. Use it whenever you run inside a Krad ADE terminal \
     or chat.";
const SKILL_BODY: &str = "Run `krad help` for the agents bus guide of the Krad ADE you run in, \
     and `krad help lead` when you are a session's lead. Follow that guide: it always matches the \
     installed app, so prefer it to anything you remember about `krad`.";
const CLAUDE_NAME: &str = "claude";
const CODEX_NAME: &str = "codex";
const OPENCODE_NAME: &str = "opencode";

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationAgent {
    Claude,
    Codex,
    Opencode,
}

impl IntegrationAgent {
    pub const ALL: [Self; 3] = [Self::Claude, Self::Codex, Self::Opencode];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Claude => CLAUDE_NAME,
            Self::Codex => CODEX_NAME,
            Self::Opencode => OPENCODE_NAME,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
            Self::Opencode => "opencode",
        }
    }

    #[must_use]
    pub const fn skill_root(self) -> SkillRoot {
        match self {
            Self::Claude => SkillRoot::Claude,
            Self::Codex | Self::Opencode => SkillRoot::Shared,
        }
    }
}

impl fmt::Display for IntegrationAgent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

const UNKNOWN_AGENT: &str = "use claude, codex or opencode";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownIntegrationAgent(pub String);

impl fmt::Display for UnknownIntegrationAgent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "unknown agent `{}`; {UNKNOWN_AGENT}", self.0)
    }
}

impl std::error::Error for UnknownIntegrationAgent {}

impl FromStr for IntegrationAgent {
    type Err = UnknownIntegrationAgent;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|agent| agent.name() == text)
            .ok_or_else(|| UnknownIntegrationAgent(text.to_owned()))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillRoot {
    Claude,
    Shared,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationScope {
    User,
    Project,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntegrationBase {
    User {
        home: PathBuf,
        claude_config: Option<PathBuf>,
    },
    Project {
        root: PathBuf,
    },
}

impl IntegrationBase {
    #[must_use]
    pub const fn scope(&self) -> IntegrationScope {
        match self {
            Self::User { .. } => IntegrationScope::User,
            Self::Project { .. } => IntegrationScope::Project,
        }
    }

    #[must_use]
    pub fn skills_dir(&self, root: SkillRoot) -> PathBuf {
        let (base, claude_config) = match self {
            Self::User {
                home,
                claude_config,
            } => (home, claude_config.as_ref()),
            Self::Project { root } => (root, None),
        };
        match (root, claude_config) {
            (SkillRoot::Claude, Some(config)) => config.join(SKILLS_DIR),
            (SkillRoot::Claude, None) => base.join(CLAUDE_DIR).join(SKILLS_DIR),
            (SkillRoot::Shared, _) => base.join(AGENTS_DIR).join(SKILLS_DIR),
        }
    }

    #[must_use]
    pub fn skill_file(&self, root: SkillRoot) -> PathBuf {
        integration_skill_file(&self.skills_dir(root))
    }
}

#[must_use]
pub fn integration_skill_file(skills_dir: &Path) -> PathBuf {
    skills_dir.join(INTEGRATION_SKILL).join(SKILL_FILE)
}

#[must_use]
pub fn integration_skill() -> String {
    format!(
        "---\nname: {INTEGRATION_SKILL}\ndescription: {SKILL_DESCRIPTION}\nmetadata:\n  krad-integration: \"{INTEGRATION_VERSION}\"\n---\n\n{INTEGRATION_MARKER}\n\n{SKILL_BODY}\n"
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkillOnDisk {
    Absent,
    Unreadable,
    Text(String),
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationState {
    Current,
    Outdated,
    Missing,
    Foreign,
    Unreadable,
}

impl IntegrationState {
    #[must_use]
    pub fn of(found: &SkillOnDisk) -> Self {
        match found {
            SkillOnDisk::Absent => Self::Missing,
            SkillOnDisk::Unreadable => Self::Unreadable,
            SkillOnDisk::Text(text) if !text.contains(INTEGRATION_MARKER) => Self::Foreign,
            SkillOnDisk::Text(text) if *text == integration_skill() => Self::Current,
            SkillOnDisk::Text(_) => Self::Outdated,
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Outdated => "outdated",
            Self::Missing => "missing",
            Self::Foreign => "foreign",
            Self::Unreadable => "unreadable",
        }
    }

    #[must_use]
    pub const fn on_setup(self, force: Force) -> IntegrationAction {
        match (self, force) {
            (Self::Missing, _) => IntegrationAction::Installed,
            (Self::Outdated, _) => IntegrationAction::Updated,
            (Self::Current, _) => IntegrationAction::Unchanged,
            (Self::Foreign, Force::Replace) => IntegrationAction::Replaced,
            (Self::Foreign, Force::Keep) | (Self::Unreadable, _) => IntegrationAction::Skipped,
        }
    }

    #[must_use]
    pub const fn on_remove(self) -> IntegrationAction {
        match self {
            Self::Current | Self::Outdated => IntegrationAction::Removed,
            Self::Missing => IntegrationAction::Absent,
            Self::Foreign | Self::Unreadable => IntegrationAction::Skipped,
        }
    }
}

impl fmt::Display for IntegrationState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Force {
    #[default]
    Keep,
    Replace,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationAction {
    Installed,
    Updated,
    Replaced,
    Unchanged,
    Removed,
    Absent,
    Skipped,
}

impl IntegrationAction {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Installed => "installed",
            Self::Updated => "updated",
            Self::Replaced => "replaced",
            Self::Unchanged => "unchanged",
            Self::Removed => "removed",
            Self::Absent => "absent",
            Self::Skipped => "skipped",
        }
    }

    #[must_use]
    pub const fn writes(self) -> bool {
        matches!(self, Self::Installed | Self::Updated | Self::Replaced)
    }

    #[must_use]
    pub const fn deletes(self) -> bool {
        matches!(self, Self::Removed)
    }
}

impl fmt::Display for IntegrationAction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationTask {
    Setup,
    Status,
    Remove,
}

impl IntegrationTask {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Setup => "setup",
            Self::Status => "status",
            Self::Remove => "remove",
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationItemKind {
    Skill,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntegrationAgentFound {
    pub agent: IntegrationAgent,
    pub detected: bool,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntegrationItem {
    pub kind: IntegrationItemKind,
    pub agents: Vec<IntegrationAgent>,
    pub path: PathBuf,
    pub state: IntegrationState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<IntegrationAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntegrationReport {
    pub task: IntegrationTask,
    pub scope: IntegrationScope,
    pub dry_run: bool,
    pub agents: Vec<IntegrationAgentFound>,
    pub items: Vec<IntegrationItem>,
}

impl IntegrationReport {
    #[must_use]
    pub fn failed(&self) -> bool {
        self.items.iter().any(|item| item.error.is_some())
    }

    #[must_use]
    pub fn skipped_foreign(&self) -> bool {
        self.items.iter().any(|item| {
            item.state == IntegrationState::Foreign
                && item.action == Some(IntegrationAction::Skipped)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user() -> IntegrationBase {
        IntegrationBase::User {
            home: PathBuf::from("/home/me"),
            claude_config: None,
        }
    }

    #[test]
    fn claude_reads_its_own_folder_and_codex_and_opencode_share_one() {
        let base = user();
        assert_eq!(
            base.skill_file(IntegrationAgent::Claude.skill_root()),
            PathBuf::from("/home/me/.claude/skills/krad/SKILL.md")
        );
        assert_eq!(
            base.skill_file(IntegrationAgent::Codex.skill_root()),
            PathBuf::from("/home/me/.agents/skills/krad/SKILL.md")
        );
        assert_eq!(
            IntegrationAgent::Opencode.skill_root(),
            IntegrationAgent::Codex.skill_root()
        );
        let project = IntegrationBase::Project {
            root: PathBuf::from("/src/app"),
        };
        assert_eq!(project.scope(), IntegrationScope::Project);
        assert_eq!(
            project.skill_file(SkillRoot::Shared),
            PathBuf::from("/src/app/.agents/skills/krad/SKILL.md")
        );
    }

    #[test]
    fn claude_s_config_folder_moves_its_user_skills() {
        let base = IntegrationBase::User {
            home: PathBuf::from("/home/me"),
            claude_config: Some(PathBuf::from("/cfg/claude")),
        };
        assert_eq!(
            base.skill_file(SkillRoot::Claude),
            PathBuf::from("/cfg/claude/skills/krad/SKILL.md")
        );
        assert_eq!(
            base.skill_file(SkillRoot::Shared),
            PathBuf::from("/home/me/.agents/skills/krad/SKILL.md")
        );
    }

    #[test]
    fn the_skill_carries_its_name_version_and_marker() {
        let skill = integration_skill();
        assert!(skill.starts_with("---\nname: krad\ndescription: "));
        assert!(skill.contains("  krad-integration: \"1\"\n---\n"));
        assert!(skill.contains(INTEGRATION_MARKER));
        assert!(skill.contains("krad help"));
    }

    #[test]
    fn a_skill_on_disk_reads_as_its_state() {
        let ours = integration_skill();
        assert_eq!(
            IntegrationState::of(&SkillOnDisk::Text(ours.clone())),
            IntegrationState::Current
        );
        let edited = ours.replace("krad help lead", "krad help");
        assert_eq!(
            IntegrationState::of(&SkillOnDisk::Text(edited)),
            IntegrationState::Outdated
        );
        assert_eq!(
            IntegrationState::of(&SkillOnDisk::Text("---\nname: krad\n---\n".to_owned())),
            IntegrationState::Foreign
        );
        assert_eq!(
            IntegrationState::of(&SkillOnDisk::Absent),
            IntegrationState::Missing
        );
        assert_eq!(
            IntegrationState::of(&SkillOnDisk::Unreadable),
            IntegrationState::Unreadable
        );
    }

    #[test]
    fn setup_and_remove_leave_foreign_skills_alone_unless_forced() {
        use IntegrationAction as Action;
        use IntegrationState as State;
        assert_eq!(State::Missing.on_setup(Force::Keep), Action::Installed);
        assert_eq!(State::Outdated.on_setup(Force::Keep), Action::Updated);
        assert_eq!(State::Current.on_setup(Force::Keep), Action::Unchanged);
        assert_eq!(State::Foreign.on_setup(Force::Keep), Action::Skipped);
        assert_eq!(State::Foreign.on_setup(Force::Replace), Action::Replaced);
        assert_eq!(State::Unreadable.on_setup(Force::Replace), Action::Skipped);
        assert_eq!(State::Current.on_remove(), Action::Removed);
        assert_eq!(State::Outdated.on_remove(), Action::Removed);
        assert_eq!(State::Missing.on_remove(), Action::Absent);
        assert_eq!(State::Foreign.on_remove(), Action::Skipped);
        assert!(Action::Replaced.writes() && !Action::Unchanged.writes());
    }

    #[test]
    fn agents_parse_by_their_program_names() {
        assert_eq!("codex".parse(), Ok(IntegrationAgent::Codex));
        assert!("pi".parse::<IntegrationAgent>().is_err());
    }
}
