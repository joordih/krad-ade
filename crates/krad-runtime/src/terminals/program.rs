use krad_domain::{
    AppId, BlockKind, ProgramReport, ProgramState, Progress, RecordId, ReportedState, StateReport,
    StatusText,
};
use krad_session::{ProgramSignal, ReportKind, ReportState, StatusReport};

const fn reported(state: ReportState) -> ReportedState {
    match state {
        ReportState::Idle => ReportedState::Is(ProgramState::Idle),
        ReportState::Working => ReportedState::Is(ProgramState::Working),
        ReportState::Done => ReportedState::Is(ProgramState::Done),
        ReportState::Blocked => ReportedState::Is(ProgramState::Blocked),
        ReportState::Error => ReportedState::Is(ProgramState::Error),
        ReportState::Clear => ReportedState::Clear,
    }
}

const fn block_kind(kind: ReportKind) -> BlockKind {
    match kind {
        ReportKind::Permission => BlockKind::Permission,
        ReportKind::Question => BlockKind::Question,
        ReportKind::Auth => BlockKind::Auth,
    }
}

fn report(status: &StatusReport) -> Option<ProgramReport> {
    Some(ProgramReport {
        id: RecordId::parse(&status.id)?,
        state: reported(status.state),
        kind: status.kind.map(block_kind),
        progress: status
            .progress
            .and_then(|percent| Progress::try_from(percent).ok()),
        app: AppId::parse(&status.app),
        title: StatusText::new(&status.title),
        message: StatusText::new(&status.message),
    })
}

pub(crate) fn state_report(signal: &ProgramSignal) -> Option<StateReport> {
    match signal {
        ProgramSignal::Report(status) => report(status).map(StateReport::Program),
        ProgramSignal::PromptStarted => Some(StateReport::PromptStarted),
    }
}
