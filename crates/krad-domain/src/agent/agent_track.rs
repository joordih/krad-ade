use crate::{AgentState, ProgramRecord, ProgramRecords, ProgramReport, StateReason};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum StateSource {
    Heuristic,
    Hooks,
    Program,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StateReport {
    Heuristic(AgentState),
    Hook(AgentState),
    Chat(AgentState),
    Program(ProgramReport),
    PromptStarted,
    Reset,
    Exited,
    Seen,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct AgentTrack {
    hooked: bool,
    program: ProgramRecords,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Decision {
    pub state: Option<AgentState>,
    pub records_changed: bool,
}

impl AgentTrack {
    #[must_use]
    pub fn source(&self) -> StateSource {
        if !self.program.is_empty() {
            StateSource::Program
        } else if self.hooked {
            StateSource::Hooks
        } else {
            StateSource::Heuristic
        }
    }

    #[must_use]
    pub const fn records(&self) -> &ProgramRecords {
        &self.program
    }

    #[must_use]
    pub fn leading_record(&self) -> Option<&ProgramRecord> {
        self.program.most_urgent()
    }

    #[must_use]
    pub fn reason(&self) -> Option<StateReason> {
        self.leading_record().and_then(ProgramRecord::reason)
    }

    pub fn decide(&mut self, current: AgentState, report: StateReport) -> Decision {
        let program_before = self.source() == StateSource::Program;
        let (wanted, records_changed) = match report {
            StateReport::Heuristic(state) => (
                (self.source() == StateSource::Heuristic).then_some(state),
                false,
            ),
            StateReport::Hook(state) => {
                self.hooked = true;
                (
                    (self.source() == StateSource::Hooks).then_some(state),
                    false,
                )
            }
            StateReport::Chat(state) => (Some(state), false),
            StateReport::Program(report) => {
                let changed = self.program.apply(report);
                (self.program_state(), changed)
            }
            StateReport::PromptStarted => {
                let changed = self.program.drop_transient();
                (self.program_state().filter(|_| changed), changed)
            }
            StateReport::Reset => (None, self.program.clear_all()),
            StateReport::Exited => {
                let changed = self.program.drop_transient();
                (
                    Some(self.program_state().unwrap_or(AgentState::Idle)),
                    changed,
                )
            }
            StateReport::Seen => {
                let changed = self.program.mark_seen();
                let next = match (current, self.program_state()) {
                    (_, Some(state)) if changed => Some(state),
                    (AgentState::Done, _) => Some(AgentState::Idle),
                    _ => None,
                };
                (next, changed)
            }
        };
        let left_program = program_before && self.source() != StateSource::Program;
        let fallback = left_program.then_some(match current {
            AgentState::Working | AgentState::WaitingForInput => AgentState::Idle,
            settled => settled,
        });
        Decision {
            state: wanted.or(fallback).filter(|state| *state != current),
            records_changed,
        }
    }

    fn program_state(&self) -> Option<AgentState> {
        self.leading_record().map(ProgramRecord::agent_state)
    }
}

#[cfg(test)]
mod tests;
