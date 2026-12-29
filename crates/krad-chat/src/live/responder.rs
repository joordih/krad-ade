use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FormValue {
    pub(crate) label: String,
    pub(crate) value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FormSlot {
    pub(crate) key: String,
    pub(crate) many: bool,
    pub(crate) values: Vec<FormValue>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ClaudeAsk {
    pub(crate) request_id: String,
    pub(crate) input: Value,
    pub(crate) suggestions: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Responder {
    ClaudeCode(ClaudeAsk),
    Engine {
        call: String,
    },
    OpencodePermission {
        session: String,
        request: String,
        savable: bool,
    },
    OpencodeForm {
        session: String,
        form: String,
        slots: Vec<FormSlot>,
    },
    Codex {
        id: RpcId,
        ask: CodexAsk,
    },
    Acp {
        ask: u64,
        child: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CodexAsk {
    Command {
        amendment: Option<Vec<String>>,
        for_session: bool,
        declinable: bool,
    },
    FileChange,
    UserInput {
        questions: Vec<String>,
    },
    Permissions {
        requested: Value,
    },
}

impl CodexAsk {
    pub(crate) const fn can_allow_always(&self) -> bool {
        match self {
            Self::Command {
                amendment,
                for_session,
                ..
            } => *for_session || amendment.is_some(),
            Self::FileChange | Self::Permissions { .. } => true,
            Self::UserInput { .. } => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(untagged)]
pub(crate) enum RpcId {
    Number(i64),
    Text(String),
}
