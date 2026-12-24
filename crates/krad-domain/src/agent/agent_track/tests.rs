use super::*;
use crate::{ProgramState, RecordId, ReportedState};

fn program(state: ProgramState) -> StateReport {
    StateReport::Program(ProgramReport {
        id: RecordId::default(),
        state: ReportedState::Is(state),
        kind: None,
        progress: None,
        app: None,
        title: None,
        message: None,
    })
}

fn cleared() -> StateReport {
    StateReport::Program(ProgramReport::clear_all())
}

struct Agent {
    track: AgentTrack,
    state: AgentState,
}

impl Agent {
    fn new() -> Self {
        Self {
            track: AgentTrack::default(),
            state: AgentState::Idle,
        }
    }

    fn hear(&mut self, report: StateReport) -> Option<AgentState> {
        let decided = self.track.decide(self.state, report).state;
        if let Some(state) = decided {
            self.state = state;
        }
        decided
    }
}

#[test]
fn the_heuristics_decide_until_a_hook_arrives() {
    let mut agent = Agent::new();
    assert_eq!(
        agent.hear(StateReport::Heuristic(AgentState::Working)),
        Some(AgentState::Working)
    );
    assert_eq!(
        agent.hear(StateReport::Heuristic(AgentState::Working)),
        None
    );
    assert_eq!(
        agent.hear(StateReport::Hook(AgentState::Done)),
        Some(AgentState::Done)
    );
    assert_eq!(agent.track.source(), StateSource::Hooks);
    assert_eq!(
        agent.hear(StateReport::Heuristic(AgentState::WaitingForInput)),
        None
    );
}

#[test]
fn a_program_s_report_wins_over_hooks_until_it_clears() {
    let mut agent = Agent::new();
    agent.hear(StateReport::Hook(AgentState::Working));
    assert_eq!(
        agent.hear(program(ProgramState::Blocked)),
        Some(AgentState::WaitingForInput)
    );
    assert_eq!(agent.track.source(), StateSource::Program);
    assert_eq!(agent.hear(StateReport::Hook(AgentState::Done)), None);
    assert_eq!(agent.hear(cleared()), Some(AgentState::Idle));
    assert_eq!(agent.track.source(), StateSource::Hooks);
    assert_eq!(
        agent.hear(StateReport::Hook(AgentState::Working)),
        Some(AgentState::Working)
    );
}

#[test]
fn an_error_reads_as_done_with_its_reason_until_seen() {
    let mut agent = Agent::new();
    assert_eq!(
        agent.hear(program(ProgramState::Error)),
        Some(AgentState::Done)
    );
    assert_eq!(agent.track.reason(), Some(StateReason::ProgramFailed));
    assert_eq!(agent.hear(StateReport::PromptStarted), None);
    assert_eq!(agent.hear(StateReport::Seen), Some(AgentState::Idle));
    assert_eq!(agent.track.source(), StateSource::Heuristic);
}

#[test]
fn a_prompt_or_the_end_of_the_process_drops_working_records() {
    let mut agent = Agent::new();
    agent.hear(program(ProgramState::Working));
    assert_eq!(
        agent.hear(StateReport::PromptStarted),
        Some(AgentState::Idle)
    );
    assert_eq!(agent.track.source(), StateSource::Heuristic);
    agent.hear(program(ProgramState::Working));
    assert_eq!(agent.hear(StateReport::Exited), Some(AgentState::Idle));
}

#[test]
fn a_done_record_survives_the_end_of_its_process() {
    let mut agent = Agent::new();
    agent.hear(program(ProgramState::Done));
    assert_eq!(agent.hear(StateReport::Exited), None);
    assert_eq!(agent.state, AgentState::Done);
}

#[test]
fn seeing_a_finished_agent_makes_it_idle() {
    let mut agent = Agent::new();
    agent.hear(StateReport::Hook(AgentState::Done));
    assert_eq!(agent.hear(StateReport::Seen), Some(AgentState::Idle));
    assert_eq!(agent.hear(StateReport::Seen), None);
}

#[test]
fn a_reset_forgets_the_records_without_deciding() {
    let mut agent = Agent::new();
    agent.hear(program(ProgramState::Working));
    let decided = agent.track.decide(agent.state, StateReport::Reset);
    assert!(decided.records_changed);
    assert_eq!(agent.track.source(), StateSource::Heuristic);
}

#[test]
fn chats_always_decide() {
    let mut agent = Agent::new();
    agent.hear(StateReport::Hook(AgentState::Idle));
    assert_eq!(
        agent.hear(StateReport::Chat(AgentState::Working)),
        Some(AgentState::Working)
    );
}
