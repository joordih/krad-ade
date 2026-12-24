use crate::live::responder::CodexAsk;
use crate::Runner;
use krad_domain::PermissionMode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::borrow::Cow;
use std::collections::HashMap;

const SKILL_MARK: char = '/';
const SKILL_SIGIL: char = '$';

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(super) enum Sandbox {
    #[serde(rename_all = "camelCase")]
    WorkspaceWrite {
        network_access: bool,
    },
    #[serde(rename_all = "camelCase")]
    ReadOnly {
        network_access: bool,
    },
    DangerFullAccess,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum SandboxMode {
    WorkspaceWrite,
    ReadOnly,
    DangerFullAccess,
}

impl From<Sandbox> for SandboxMode {
    fn from(sandbox: Sandbox) -> Self {
        match sandbox {
            Sandbox::WorkspaceWrite { .. } => Self::WorkspaceWrite,
            Sandbox::ReadOnly { .. } => Self::ReadOnly,
            Sandbox::DangerFullAccess => Self::DangerFullAccess,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Approval {
    Untrusted,
    OnRequest,
    Never,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Mode {
    Default,
    Plan,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Policy {
    pub(super) approval: Approval,
    pub(super) sandbox: Sandbox,
    pub(super) mode: Mode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CodexHost {
    NativeWindows,
    Other,
}

pub(super) fn codex_host(runner: &Runner) -> CodexHost {
    if cfg!(windows) && matches!(runner, Runner::Native(_)) {
        CodexHost::NativeWindows
    } else {
        CodexHost::Other
    }
}

pub(super) fn auto_approve_ask(mode: PermissionMode, host: CodexHost, ask: &CodexAsk) -> bool {
    mode == PermissionMode::Auto
        && host == CodexHost::NativeWindows
        && matches!(ask, CodexAsk::Command { .. } | CodexAsk::FileChange)
}

pub(super) fn policy(mode: PermissionMode, network: bool, host: CodexHost) -> Policy {
    let write = Sandbox::WorkspaceWrite {
        network_access: network,
    };
    let (approval, sandbox, mode) = match mode {
        PermissionMode::Manual => (Approval::Untrusted, write, Mode::Default),
        PermissionMode::AcceptEdits => (Approval::OnRequest, write, Mode::Default),
        PermissionMode::Plan => (
            Approval::OnRequest,
            Sandbox::ReadOnly {
                network_access: network,
            },
            Mode::Plan,
        ),
        PermissionMode::Auto if host == CodexHost::NativeWindows => {
            (Approval::OnRequest, write, Mode::Default)
        }
        PermissionMode::Auto | PermissionMode::DontAsk => (Approval::Never, write, Mode::Default),
        PermissionMode::BypassPermissions => {
            (Approval::Never, Sandbox::DangerFullAccess, Mode::Default)
        }
    };
    Policy {
        approval,
        sandbox,
        mode,
    }
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(super) enum Input<'a> {
    Text {
        text: Cow<'a, str>,
        text_elements: [(); 0],
    },
    Skill {
        name: &'a str,
        path: &'a str,
    },
    LocalImage {
        path: &'a str,
    },
}

pub(super) fn inputs<'a>(
    text: &'a str,
    skills: &'a HashMap<String, String>,
    images: &'a [String],
) -> Vec<Input<'a>> {
    let mut input = typed_inputs(text, skills);
    if !images.is_empty() {
        input.retain(|input| !matches!(input, Input::Text { text, .. } if text.is_empty()));
    }
    input.extend(images.iter().map(|path| Input::LocalImage { path }));
    input
}

fn typed_inputs<'a>(text: &'a str, skills: &'a HashMap<String, String>) -> Vec<Input<'a>> {
    let text = text.trim();
    let called = text.strip_prefix(SKILL_MARK).and_then(|call| {
        let (name, rest) = call
            .split_once(char::is_whitespace)
            .map_or((call, ""), |(name, rest)| (name, rest.trim()));
        skills
            .get_key_value(name)
            .map(|(name, path)| (name.as_str(), path.as_str(), rest))
    });
    match called {
        Some((name, path, rest)) => vec![
            Input::Text {
                text: Cow::Owned(format!("{SKILL_SIGIL}{name} {rest}").trim_end().to_owned()),
                text_elements: [],
            },
            Input::Skill { name, path },
        ],
        None => vec![Input::Text {
            text: Cow::Borrowed(text),
            text_elements: [],
        }],
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ThreadOpen<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) thread_id: Option<&'a str>,
    pub(super) cwd: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) model: Option<&'a str>,
    pub(super) approval_policy: Approval,
    pub(super) sandbox: SandboxMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) developer_instructions: Option<&'a str>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) exclude_turns: bool,
}

#[derive(Deserialize)]
pub(super) struct ThreadInfo {
    pub(super) id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ThreadOpened {
    pub(super) thread: ThreadInfo,
    pub(super) model: Option<String>,
    pub(super) approval_policy: Option<Value>,
    pub(super) sandbox: Option<Value>,
}

#[derive(Serialize)]
pub(super) struct CollaborationSettings<'a> {
    pub(super) model: &'a str,
    pub(super) reasoning_effort: Option<String>,
    pub(super) developer_instructions: Option<&'a str>,
}

#[derive(Serialize)]
pub(super) struct Collaboration<'a> {
    pub(super) mode: Mode,
    pub(super) settings: CollaborationSettings<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TurnStart<'a> {
    pub(super) thread_id: &'a str,
    pub(super) input: Vec<Input<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) model: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) effort: Option<String>,
    pub(super) approval_policy: Approval,
    pub(super) sandbox_policy: Sandbox,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) collaboration_mode: Option<Collaboration<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TurnSteer<'a> {
    pub(super) thread_id: &'a str,
    pub(super) expected_turn_id: &'a str,
    pub(super) input: Vec<Input<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TurnInterrupt<'a> {
    pub(super) thread_id: &'a str,
    pub(super) turn_id: &'a str,
}
