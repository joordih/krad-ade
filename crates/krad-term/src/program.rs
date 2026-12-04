use libghostty_vt::terminal::{
    ProgramStatus, ProgramStatusKind, ProgramStatusState, SemanticPrompt, SemanticPromptKind,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReportState {
    Idle,
    Working,
    Done,
    Blocked,
    Error,
    Clear,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReportKind {
    Permission,
    Question,
    Auth,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StatusReport {
    pub state: ReportState,
    pub kind: Option<ReportKind>,
    pub progress: Option<u8>,
    pub id: String,
    pub app: String,
    pub title: String,
    pub message: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ProgramSignal {
    Report(StatusReport),
    PromptStarted,
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

const fn state_of(state: ProgramStatusState) -> Option<ReportState> {
    match state {
        ProgramStatusState::Idle => Some(ReportState::Idle),
        ProgramStatusState::Working => Some(ReportState::Working),
        ProgramStatusState::Done => Some(ReportState::Done),
        ProgramStatusState::Blocked => Some(ReportState::Blocked),
        ProgramStatusState::Error => Some(ReportState::Error),
        ProgramStatusState::Clear => Some(ReportState::Clear),
        _ => None,
    }
}

const fn kind_of(kind: ProgramStatusKind) -> Option<ReportKind> {
    match kind {
        ProgramStatusKind::Permission => Some(ReportKind::Permission),
        ProgramStatusKind::Question => Some(ReportKind::Question),
        ProgramStatusKind::Auth => Some(ReportKind::Auth),
        _ => None,
    }
}

pub(crate) fn signal_of_report(report: ProgramStatus<'_>) -> Option<ProgramSignal> {
    let state = state_of(report.state().ok()?)?;
    Some(ProgramSignal::Report(StatusReport {
        state,
        kind: report.kind().ok().and_then(kind_of),
        progress: report.progress(),
        id: text(report.id()),
        app: text(report.app()),
        title: text(report.title()),
        message: text(report.message()),
    }))
}

pub(crate) fn signal_of_prompt(prompt: SemanticPrompt<'_>) -> Option<ProgramSignal> {
    matches!(prompt.kind(), Ok(SemanticPromptKind::PromptStart))
        .then_some(ProgramSignal::PromptStarted)
}
