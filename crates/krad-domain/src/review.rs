mod ci_fix;
pub(crate) mod code_host;
pub(crate) mod github;
pub(crate) mod gitlab;
mod issue;
mod job_log;
mod remote;

use std::fmt;
use std::str::FromStr;

pub use ci_fix::{ci_fix_prompt, ChangeStat, CiFailure, SUMMARY_FILES_LIMIT};
pub use issue::{
    sort_issues, Issue, IssueActivity, IssueComment, IssueEvent, IssueEventKind, IssuePage,
    IssueQuery, IssueSort, IssueState, IssueStateFilter, LinkedRequest, ListPage, TimelineEntry,
};
pub(crate) use job_log::redact_secrets;
pub use job_log::{
    read_log_line, strip_ansi, JobLog, StepLines, LOG_EXCERPT_LINES, MAX_LOG_LINE_BYTES,
};
pub use remote::{project_on_host, remote_project, resolve_ssh_alias, RemoteProject};

const PATH_SEPARATOR: char = '/';

macro_rules! numeric_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(
            Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default, serde::Serialize,
            serde::Deserialize,
        )]
        #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
        #[serde(transparent)]
        pub struct $name(pub u64);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

numeric_id!(UserId);
numeric_id!(MergeRequestIid);
numeric_id!(NoteId);
numeric_id!(PipelineId);
numeric_id!(JobId);
numeric_id!(IssueNumber);

#[derive(Clone, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(as = "String"))]
#[serde(try_from = "String", into = "String")]
pub struct ProjectPath(String);

#[derive(Debug, PartialEq, Eq)]
pub struct InvalidProjectPath;

impl fmt::Display for InvalidProjectPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("A project path looks like group/project")
    }
}

impl std::error::Error for InvalidProjectPath {}

impl FromStr for ProjectPath {
    type Err = InvalidProjectPath;

    fn from_str(path: &str) -> Result<Self, InvalidProjectPath> {
        let path = path.trim().trim_matches(PATH_SEPARATOR);
        if path.is_empty() || path.split(PATH_SEPARATOR).any(str::is_empty) {
            return Err(InvalidProjectPath);
        }
        Ok(Self(path.to_owned()))
    }
}

impl TryFrom<String> for ProjectPath {
    type Error = InvalidProjectPath;

    fn try_from(path: String) -> Result<Self, InvalidProjectPath> {
        path.parse()
    }
}

impl From<ProjectPath> for String {
    fn from(path: ProjectPath) -> Self {
        path.0
    }
}

impl fmt::Display for ProjectPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl AsRef<str> for ProjectPath {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Default, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum HeadRepository {
    #[default]
    Same,
    Fork(Option<ProjectPath>),
}

impl HeadRepository {
    #[must_use]
    pub fn lives_in(&self, project: &ProjectPath) -> bool {
        match self {
            Self::Same => true,
            Self::Fork(Some(fork)) => fork.0.eq_ignore_ascii_case(&project.0),
            Self::Fork(None) => false,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct CommitSha(pub String);

const SHORT_SHA_LEN: usize = 7;

impl CommitSha {
    #[must_use]
    pub fn short(&self) -> &str {
        self.0.get(..SHORT_SHA_LEN).unwrap_or(&self.0)
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct DiscussionId(pub String);

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct User {
    pub id: UserId,
    pub username: String,
    pub name: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum MergeRequestState {
    Opened,
    Closed,
    Locked,
    Merged,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum MergeStatus {
    Mergeable,
    Checking,
    Unchecked,
    Conflict,
    NeedRebase,
    NotApproved,
    DiscussionsNotResolved,
    DraftStatus,
    CiMustPass,
    CiStillRunning,
    Other,
}

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MergeRequest {
    pub iid: MergeRequestIid,
    pub title: String,
    pub description: Option<String>,
    pub state: MergeRequestState,
    pub draft: bool,
    pub author: User,
    pub reviewers: Vec<User>,
    pub source_branch: String,
    pub head_repository: HeadRepository,
    pub target_branch: String,
    pub sha: Option<CommitSha>,
    pub detailed_merge_status: Option<MergeStatus>,
    pub has_conflicts: bool,
    pub user_notes_count: u32,
    pub web_url: String,
    pub created_at: String,
    pub updated_at: String,
    pub head_pipeline: Option<Pipeline>,
    pub diff_refs: Option<DiffRefs>,
}

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DiffRefs {
    pub base_sha: CommitSha,
    pub head_sha: CommitSha,
}

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Commit {
    pub id: CommitSha,
    pub short_id: String,
    pub title: String,
    pub message: String,
    pub author_name: String,
    pub authored_date: Option<String>,
    pub web_url: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Change {
    pub old_path: String,
    pub new_path: String,
    pub diff: String,
    pub new_file: bool,
    pub renamed_file: bool,
    pub deleted_file: bool,
}

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Discussion {
    pub id: DiscussionId,
    pub individual_note: bool,
    pub notes: Vec<Note>,
}

impl Discussion {
    #[must_use]
    pub fn is_resolvable(&self) -> bool {
        self.notes.iter().any(|note| note.resolvable)
    }

    #[must_use]
    pub fn is_resolved(&self) -> bool {
        self.is_resolvable()
            && self
                .notes
                .iter()
                .filter(|note| note.resolvable)
                .all(|note| note.resolved)
    }
}

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Note {
    pub id: NoteId,
    pub body: String,
    pub author: User,
    pub created_at: String,
    pub system: bool,
    pub resolvable: bool,
    pub resolved: bool,
    pub position: Option<NotePosition>,
}

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct NotePosition {
    pub old_path: Option<String>,
    pub new_path: Option<String>,
    pub old_line: Option<u32>,
    pub new_line: Option<u32>,
}

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Approvals {
    pub approved: bool,
    pub approvals_required: u32,
    pub approvals_left: u32,
    pub approved_by: Vec<Approval>,
}

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Approval {
    pub user: User,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum CiStatus {
    Created,
    WaitingForResource,
    Preparing,
    Pending,
    Running,
    Success,
    Failed,
    Canceling,
    Canceled,
    Skipped,
    Manual,
    Scheduled,
    Other,
}

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Pipeline {
    pub id: PipelineId,
    pub sha: CommitSha,
    pub git_ref: String,
    pub status: CiStatus,
    pub web_url: String,
    pub created_at: Option<String>,
    pub duration: Option<u64>,
}

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Job {
    pub id: JobId,
    pub name: String,
    pub stage: String,
    pub status: CiStatus,
    pub web_url: String,
    pub duration: Option<f64>,
}

#[derive(
    Clone, Copy, PartialEq, Eq, Hash, Debug, Default, serde::Serialize, serde::Deserialize,
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum StateFilter {
    #[default]
    Opened,
    Merged,
    Closed,
    All,
}

#[derive(
    Clone, Copy, PartialEq, Eq, Hash, Debug, Default, serde::Serialize, serde::Deserialize,
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(rename = "ReviewScope"))]
pub enum Scope {
    #[default]
    All,
    CreatedByMe,
    AssignedToMe,
}

#[derive(
    Clone, Copy, PartialEq, Eq, Hash, Debug, Default, serde::Serialize, serde::Deserialize,
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MergeRequestQuery {
    pub state: StateFilter,
    pub scope: Scope,
    pub reviewer: Option<UserId>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NewMergeRequest {
    pub source_branch: String,
    pub target_branch: String,
    pub title: String,
    pub description: String,
}

#[derive(Clone, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MergeOptions {
    pub sha: Option<CommitSha>,
    pub squash: bool,
    pub should_remove_source_branch: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fork_head_lives_in_the_project_only_when_it_names_it() -> Result<(), InvalidProjectPath> {
        let project: ProjectPath = "acme/app".parse()?;
        assert!(HeadRepository::Same.lives_in(&project));
        assert!(HeadRepository::Fork(Some("Acme/App".parse()?)).lives_in(&project));
        assert!(!HeadRepository::Fork(Some("someone/app".parse()?)).lives_in(&project));
        assert!(!HeadRepository::Fork(None).lives_in(&project));
        Ok(())
    }

    #[test]
    fn project_paths_reject_empty_segments() {
        assert_eq!(
            "/group/project/"
                .parse::<ProjectPath>()
                .map(|path| path.to_string()),
            Ok("group/project".to_owned())
        );
        assert_eq!(
            "group//project".parse::<ProjectPath>(),
            Err(InvalidProjectPath)
        );
        assert_eq!(" ".parse::<ProjectPath>(), Err(InvalidProjectPath));
    }

    #[test]
    fn a_project_path_is_read_back_only_when_valid() -> serde_json::Result<()> {
        let path: ProjectPath = serde_json::from_str(r#""team/app""#)?;
        assert_eq!(serde_json::to_string(&path)?, r#""team/app""#);
        assert!(serde_json::from_str::<ProjectPath>(r#""team//app""#).is_err());
        Ok(())
    }
}
