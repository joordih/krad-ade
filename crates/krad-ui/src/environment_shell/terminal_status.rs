use krad_domain::{AgentState, ProcessRun, ProgramRecord, ProgramState};

use super::live_terminal::LiveTerminal;

use crate::components::StatusKind;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum CardStatus {
    Agent(AgentState),
    Exited,
    Failed,
}

impl CardStatus {
    pub(super) const fn agent_state(self) -> Option<AgentState> {
        match self {
            Self::Agent(state) => Some(state),
            Self::Exited | Self::Failed => None,
        }
    }

    pub(super) fn of(state: AgentState, session: Option<&LiveTerminal>) -> Self {
        match session.map(|session| session.view.status().run) {
            Some(ProcessRun::Exited { .. }) => Self::Exited,
            Some(ProcessRun::Failed { .. }) => Self::Failed,
            Some(ProcessRun::Running) | None => Self::Agent(state),
        }
    }

    pub(super) const fn with_program(self, record: Option<&ProgramRecord>) -> Self {
        let Some(record) = record else {
            return self;
        };
        match (self, record.state) {
            (Self::Agent(_), ProgramState::Error) => Self::Failed,
            (Self::Agent(AgentState::Idle), _) => Self::Agent(record.agent_state()),
            (status, _) => status,
        }
    }

    pub(super) const fn kind(self) -> StatusKind {
        match self {
            Self::Agent(state) => StatusKind::Agent(state),
            Self::Exited => StatusKind::Agent(AgentState::Idle),
            Self::Failed => StatusKind::Failed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exited_shells_rest_like_idle_ones() {
        assert_eq!(
            CardStatus::Exited.kind(),
            StatusKind::Agent(AgentState::Idle)
        );
        assert_eq!(CardStatus::Failed.kind(), StatusKind::Failed);
    }

    fn record(state: ProgramState) -> ProgramRecord {
        ProgramRecord {
            id: krad_domain::RecordId::default(),
            state,
            kind: None,
            progress: None,
            app: None,
            title: None,
            message: None,
        }
    }

    #[test]
    fn a_program_s_status_shows_on_shells_and_its_failure_on_any_tab() {
        let idle = CardStatus::Agent(AgentState::Idle);
        let blocked = record(ProgramState::Blocked);
        assert_eq!(
            idle.with_program(Some(&blocked)),
            CardStatus::Agent(AgentState::WaitingForInput)
        );
        let failed = record(ProgramState::Error);
        let working = CardStatus::Agent(AgentState::Working);
        assert_eq!(working.with_program(Some(&failed)), CardStatus::Failed);
        assert_eq!(working.with_program(Some(&blocked)), working);
        assert_eq!(
            CardStatus::Exited.with_program(Some(&failed)),
            CardStatus::Exited
        );
        assert_eq!(idle.with_program(None), idle);
    }
}
