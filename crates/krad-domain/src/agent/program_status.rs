mod text;

use serde::{Deserialize, Serialize};

use crate::{AgentState, StateReason};

pub use text::StatusText;

pub const PROGRAM_RECORDS_LIMIT: usize = 64;
const MAX_ID_SEGMENTS: usize = 8;
const MAX_ID_SEGMENT_BYTES: usize = 32;
const MAX_ID_BYTES: usize = 128;
const MAX_PROGRESS: u8 = 100;
const ID_SEPARATOR: char = '/';

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ProgramState {
    Idle,
    Working,
    Done,
    Blocked,
    Error,
}

impl ProgramState {
    const fn urgency(self) -> u8 {
        match self {
            Self::Blocked => 4,
            Self::Error => 3,
            Self::Working => 2,
            Self::Done => 1,
            Self::Idle => 0,
        }
    }

    const fn is_transient(self) -> bool {
        matches!(self, Self::Working | Self::Blocked)
    }

    const fn waits_to_be_seen(self) -> bool {
        matches!(self, Self::Done | Self::Error)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum BlockKind {
    Permission,
    Question,
    Auth,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct Progress(u8);

impl Progress {
    #[must_use]
    pub const fn percent(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for Progress {
    type Error = u8;

    fn try_from(percent: u8) -> Result<Self, Self::Error> {
        if percent <= MAX_PROGRESS {
            Ok(Self(percent))
        } else {
            Err(percent)
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct RecordId(String);

impl RecordId {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        if raw.is_empty() {
            return Some(Self::default());
        }
        let segments: Vec<&str> = raw.split(ID_SEPARATOR).collect();
        let valid = raw.len() <= MAX_ID_BYTES
            && segments.len() <= MAX_ID_SEGMENTS
            && segments.iter().all(|segment| valid_segment(segment));
        valid.then(|| Self(raw.to_owned()))
    }

    #[must_use]
    pub fn is_root(&self) -> bool {
        self.0.is_empty()
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn holds(&self, other: &Self) -> bool {
        self.is_root()
            || other.0 == self.0
            || other
                .0
                .strip_prefix(&self.0)
                .is_some_and(|rest| rest.starts_with(ID_SEPARATOR))
    }
}

fn valid_segment(segment: &str) -> bool {
    (1..=MAX_ID_SEGMENT_BYTES).contains(&segment.len())
        && segment.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '_' | '.' | '+' | '-')
        })
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct AppId(String);

impl AppId {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        valid_segment(raw).then(|| Self(raw.to_owned()))
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ReportedState {
    Is(ProgramState),
    Clear,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProgramReport {
    pub id: RecordId,
    pub state: ReportedState,
    pub kind: Option<BlockKind>,
    pub progress: Option<Progress>,
    pub app: Option<AppId>,
    pub title: Option<StatusText>,
    pub message: Option<StatusText>,
}

impl ProgramReport {
    #[must_use]
    pub fn clear_all() -> Self {
        Self {
            id: RecordId::default(),
            state: ReportedState::Clear,
            kind: None,
            progress: None,
            app: None,
            title: None,
            message: None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ProgramRecord {
    #[serde(default, skip_serializing_if = "RecordId::is_root")]
    pub id: RecordId,
    pub state: ProgramState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<BlockKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<Progress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<AppId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<StatusText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<StatusText>,
}

impl ProgramRecord {
    #[must_use]
    pub const fn agent_state(&self) -> AgentState {
        match self.state {
            ProgramState::Idle => AgentState::Idle,
            ProgramState::Working => AgentState::Working,
            ProgramState::Done | ProgramState::Error => AgentState::Done,
            ProgramState::Blocked => AgentState::WaitingForInput,
        }
    }

    #[must_use]
    pub const fn reason(&self) -> Option<StateReason> {
        match (self.state, self.kind) {
            (ProgramState::Blocked, Some(BlockKind::Permission)) => {
                Some(StateReason::PermissionPending)
            }
            (ProgramState::Blocked, Some(BlockKind::Auth)) => Some(StateReason::AuthPending),
            (ProgramState::Blocked, _) => Some(StateReason::InputPending),
            (ProgramState::Error, _) => Some(StateReason::ProgramFailed),
            (ProgramState::Working, _) => Some(StateReason::TurnStarted),
            (ProgramState::Done, _) => Some(StateReason::TurnFinished),
            (ProgramState::Idle, _) => None,
        }
    }
}

#[must_use]
pub fn leading_record(records: &[ProgramRecord]) -> Option<&ProgramRecord> {
    records
        .iter()
        .enumerate()
        .max_by_key(|(index, record)| (record.state.urgency(), *index))
        .map(|(_, record)| record)
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ProgramRecords {
    records: Vec<(u64, ProgramRecord)>,
    next: u64,
}

impl ProgramRecords {
    pub fn apply(&mut self, report: ProgramReport) -> bool {
        let ProgramReport {
            id,
            state,
            kind,
            progress,
            app,
            title,
            message,
        } = report;
        let ReportedState::Is(state) = state else {
            return self.clear(&id);
        };
        let record = ProgramRecord {
            id,
            state,
            kind: kind.filter(|_| state == ProgramState::Blocked),
            progress: progress.filter(|_| state.is_transient()),
            app,
            title,
            message,
        };
        self.next += 1;
        let stamp = self.next;
        match self
            .records
            .iter_mut()
            .find(|(_, known)| known.id == record.id)
        {
            Some(slot) if slot.1 == record => {
                slot.0 = stamp;
                return false;
            }
            Some(slot) => *slot = (stamp, record),
            None => {
                if self.records.len() >= PROGRAM_RECORDS_LIMIT {
                    self.evict_oldest();
                }
                self.records.push((stamp, record));
            }
        }
        true
    }

    fn evict_oldest(&mut self) {
        if let Some(oldest) = self
            .records
            .iter()
            .enumerate()
            .min_by_key(|(_, (stamp, _))| *stamp)
            .map(|(index, _)| index)
        {
            self.records.remove(oldest);
        }
    }

    fn clear(&mut self, id: &RecordId) -> bool {
        let before = self.records.len();
        self.records.retain(|(_, record)| !id.holds(&record.id));
        self.records.len() != before
    }

    pub fn clear_all(&mut self) -> bool {
        self.clear(&RecordId::default())
    }

    pub fn drop_transient(&mut self) -> bool {
        let before = self.records.len();
        self.records
            .retain(|(_, record)| !record.state.is_transient());
        self.records.len() != before
    }

    pub fn mark_seen(&mut self) -> bool {
        let before = self.records.len();
        self.records
            .retain(|(_, record)| !record.state.waits_to_be_seen());
        self.records.len() != before
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    #[must_use]
    pub fn most_urgent(&self) -> Option<&ProgramRecord> {
        self.records
            .iter()
            .max_by_key(|(stamp, record)| (record.state.urgency(), *stamp))
            .map(|(_, record)| record)
    }

    #[must_use]
    pub fn sorted(&self) -> Vec<ProgramRecord> {
        let mut records: Vec<ProgramRecord> = self
            .records
            .iter()
            .map(|(_, record)| record.clone())
            .collect();
        records.sort_by(|left, right| left.id.0.cmp(&right.id.0));
        records
    }
}

#[cfg(test)]
mod tests;
