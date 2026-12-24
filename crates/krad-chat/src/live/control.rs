use krad_domain::{
    AcpAuthMethod, AcpAuthStatus, AcpConfigOption, AcpModels, AcpModes, AcpPermissionKind,
    AskOutcome, ChatEvent, LimitAlert, PlanUsage, UsageReport,
};
use serde::Serialize;

use crate::live::refused::ResumeRefused;
use crate::live::responder::Responder;
use crate::live::rewind::{RewindError, Rewound};

pub use krad_domain::{
    AskAnswer, AskKind, Catalog, CommandOffer, ModelOffer, ModelSource, PickedAnswer, Question,
    QuestionOption, SourceRank,
};

#[derive(Clone, Debug, PartialEq)]
pub enum LiveEvent {
    Chat(ChatEvent),
    Ask(Box<ToolAsk>),
    Withdrawn(Box<ToolAsk>),
    Answered {
        ask: Box<ToolAsk>,
        outcome: AskOutcome,
    },
    Ready(Catalog),
    Usage(PlanUsage),
    Limit(Option<LimitAlert>),
    Spent(UsageReport),
    Notice(String),
    Titled(String),
    Rewound(Result<Rewound, RewindError>),
    Refused(ResumeRefused),
    UserMessage(String),
    ReplayEnded,
    Acp(AcpEvent),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AcpEvent {
    Modes(AcpModes),
    Models(AcpModels),
    Options(Vec<AcpConfigOption>),
    SignInNeeded(Vec<AcpAuthMethod>),
    AuthStatus {
        status: AcpAuthStatus,
        can_logout: bool,
    },
    Titled {
        request: u64,
        outcome: Result<String, String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolAsk {
    pub(crate) responder: Responder,
    pub kind: AskKind,
}

impl ToolAsk {
    #[must_use]
    pub fn same_request(&self, other: &Self) -> bool {
        self.responder == other.responder
    }

    #[must_use]
    pub fn is_child_ask(&self) -> bool {
        matches!(self.responder, Responder::Acp { child: true, .. })
    }

    #[must_use]
    pub fn can_allow_always(&self) -> bool {
        match &self.responder {
            Responder::ClaudeCode(claude) => !claude.suggestions.is_empty(),
            Responder::Engine { .. } => matches!(self.kind, AskKind::Permission { .. }),
            Responder::OpencodePermission { savable, .. } => *savable,
            Responder::OpencodeForm { .. } => false,
            Responder::Codex { ask, .. } => ask.can_allow_always(),
            Responder::Acp { .. } => match &self.kind {
                AskKind::AcpPermission { options, .. } => options
                    .iter()
                    .any(|option| option.kind == AcpPermissionKind::AllowAlways),
                _ => false,
            },
        }
    }
}

pub(crate) fn json_line(message: &impl Serialize) -> String {
    let mut line = serde_json::to_string(message)
        .unwrap_or_else(|_| unreachable!("protocol lines only have string keys"));
    line.push('\n');
    line
}
