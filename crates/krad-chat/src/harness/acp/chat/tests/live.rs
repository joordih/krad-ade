use krad_domain::{
    AcpAgentStart, AcpModeId, AcpModelId, AskAnswer, AskKind, ChatEvent, Effort, PermissionMode,
    Prompt, ResumeId, RewindPoint, RewindScope,
};
use std::collections::HashMap;
use std::io::Write as _;
use std::path::Path;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

use super::super::{spawn_acp, AcpChat, AcpConfig, AcpWanted};
use crate::harness::acp::client_side::OpenBuffers;
use crate::live::control::{AcpEvent, LiveEvent};
use crate::live::rewind::{RewindRequest, Rewound};
use crate::live::{AcpOrder, BusVars, LiveHarness, LiveSession, Order};
use crate::transport::process::Runner;

const AGENT_VAR: &str = "KRAD_ACP_LIVE_AGENT";
const AGENT_ID_VAR: &str = "KRAD_ACP_LIVE_ID";
const FOLDER_VAR: &str = "KRAD_ACP_LIVE_FOLDER";
const DEFAULT_AGENT: &str = "opencode";
const ANTIGRAVITY: &str = "agy";
const COMMAND_CODE: &str = "commandcode";
const COMMAND_CODE_ID: &str = "command-code";
const ANTIGRAVITY_ID: &str = "antigravity";
const CHEAP_MODEL: &str = "gemini-4-hydrogen";
const TURN_WAIT: Duration = Duration::from_mins(3);

struct NoBuffers;

impl OpenBuffers for NoBuffers {
    fn unsaved_text(&self, _: &Path) -> Option<String> {
        None
    }

    fn written(&self, _: &Path, _: &str) {}
}

fn built_in(id: &str) -> AcpAgentStart {
    let agent = krad_domain::built_in_acp_agents()
        .into_iter()
        .find(|agent| agent.id.as_str() == id)
        .unwrap_or_else(|| unreachable!("{id} is not a built-in ACP agent"));
    AcpAgentStart {
        agent,
        secrets: HashMap::new(),
    }
}

fn next_until(
    events: &Receiver<LiveEvent>,
    mut wanted: impl FnMut(&LiveEvent) -> bool,
) -> Vec<LiveEvent> {
    let mut seen = Vec::new();
    loop {
        let event = events
            .recv_timeout(TURN_WAIT)
            .unwrap_or_else(|_| unreachable!("the agent went quiet after {seen:?}"));
        let done = wanted(&event);
        seen.push(event);
        if done {
            return seen;
        }
    }
}

#[test]
#[ignore = "runs a real built-in ACP agent to list the sessions of a folder"]
fn a_built_in_acp_agent_lists_the_sessions_of_a_folder() {
    let program = std::env::var(AGENT_VAR).unwrap_or_else(|_| DEFAULT_AGENT.to_owned());
    let id = std::env::var(AGENT_ID_VAR).unwrap_or_else(|_| DEFAULT_AGENT.to_owned());
    let folder = std::env::var(FOLDER_VAR).unwrap_or_else(|_| {
        unreachable!("set {FOLDER_VAR} to the folder whose sessions should be listed")
    });
    let listed = crate::acp_list_sessions(
        &Runner::Native(PathBuf::from(program)),
        Path::new(&folder),
        built_in(&id),
    )
    .unwrap_or_else(|error| unreachable!("the agent lists its sessions: {error}"));
    drop(writeln!(
        std::io::stderr(),
        "listed {} sessions",
        listed.sessions.len()
    ));
}

#[test]
#[ignore = "runs a real built-in ACP agent and a model turn"]
fn a_built_in_acp_agent_opens_a_session_switches_mode_and_answers_a_prompt() {
    let program = std::env::var(AGENT_VAR).unwrap_or_else(|_| DEFAULT_AGENT.to_owned());
    let id = std::env::var(AGENT_ID_VAR).unwrap_or_else(|_| DEFAULT_AGENT.to_owned());
    let cwd = std::env::temp_dir().join(format!("krad-acp-live-{}", std::process::id()));
    std::fs::create_dir_all(&cwd)
        .unwrap_or_else(|error| unreachable!("no scratch folder: {error}"));
    let (sender, events) = channel();
    let chat = spawn_acp(
        AcpConfig {
            runner: Runner::Native(PathBuf::from(program)),
            agent: built_in(&id),
            cwd,
            mcp: Vec::new(),
            bus_vars: BusVars::default(),
            buffers: Arc::new(NoBuffers),
            model: None,
            wanted: AcpWanted::default(),
            permission: None,
            system_prompt: None,
            trusted_commands: Vec::new(),
            import_history: false,
        },
        &LiveSession::Start(crate::live::new_session_id()),
        move |event| drop(sender.send(event)),
    );
    let opened = next_until(&events, |event| matches!(event, LiveEvent::Ready(_)));
    assert!(opened
        .iter()
        .any(|event| matches!(event, LiveEvent::Chat(ChatEvent::Session(_)))));
    let modes = opened.iter().find_map(|event| match event {
        LiveEvent::Acp(AcpEvent::Modes(modes)) => Some(modes.clone()),
        _ => None,
    });
    let modes = modes.unwrap_or_else(|| unreachable!("the agent offers modes: {opened:?}"));
    assert!(opened.iter().any(|event| matches!(event, LiveEvent::Acp(AcpEvent::Models(offered)) if !offered.available.is_empty())));
    let other = modes
        .available
        .iter()
        .find(|mode| mode.id != modes.current)
        .unwrap_or_else(|| unreachable!("the agent offers more than one mode"))
        .id
        .clone();
    chat.order(Order::Acp(AcpOrder::Mode(other.clone())));
    next_until(
        &events,
        |event| matches!(event, LiveEvent::Acp(AcpEvent::Modes(modes)) if modes.current == other),
    );
    chat.order(Order::Acp(AcpOrder::Mode(modes.current.clone())));
    next_until(
        &events,
        |event| matches!(event, LiveEvent::Acp(AcpEvent::Modes(now)) if now.current == modes.current),
    );
    chat.order(Order::Send(Prompt::from(
        "Reply with the single word pong and nothing else.",
    )));
    let turn = next_until(&events, |event| {
        matches!(
            event,
            LiveEvent::Chat(ChatEvent::Done | ChatEvent::Error(_))
        )
    });
    let answer: String = turn
        .iter()
        .filter_map(|event| match event {
            LiveEvent::Chat(ChatEvent::TextDelta(text)) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        matches!(turn.last(), Some(LiveEvent::Chat(ChatEvent::Done))),
        "{turn:?}"
    );
    assert!(answer.to_lowercase().contains("pong"), "{answer}");
    chat.stop();
}

fn fresh() -> LiveSession {
    LiveSession::Start(crate::live::new_session_id())
}

fn antigravity(
    cwd: &Path,
    mode: Option<&str>,
    session: &LiveSession,
) -> (AcpChat, Receiver<LiveEvent>) {
    antigravity_permitted(cwd, mode, None, session)
}

fn antigravity_permitted(
    cwd: &Path,
    mode: Option<&str>,
    permission: Option<PermissionMode>,
    session: &LiveSession,
) -> (AcpChat, Receiver<LiveEvent>) {
    let (sender, events) = channel();
    let chat = spawn_acp(
        AcpConfig {
            runner: Runner::Native(PathBuf::from(ANTIGRAVITY)),
            agent: built_in(ANTIGRAVITY_ID),
            cwd: cwd.to_path_buf(),
            mcp: Vec::new(),
            bus_vars: BusVars::default(),
            buffers: Arc::new(NoBuffers),
            model: Some(AcpModelId(CHEAP_MODEL.to_owned())),
            wanted: AcpWanted {
                mode: mode.map(|mode| AcpModeId(mode.to_owned())),
                effort: Some(Effort::Low),
                ..AcpWanted::default()
            },
            permission,
            system_prompt: None,
            trusted_commands: Vec::new(),
            import_history: false,
        },
        session,
        move |event| drop(sender.send(event)),
    );
    (chat, events)
}

fn said(chat: &AcpChat, events: &Receiver<LiveEvent>, text: &str) -> (String, RewindPoint) {
    chat.order(Order::Send(Prompt::from(text)));
    let turn = next_until(events, is_over);
    let answer = turn
        .iter()
        .filter_map(|event| match event {
            LiveEvent::Chat(ChatEvent::TextDelta(text)) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    let point = turn.iter().find_map(|event| match event {
        LiveEvent::Chat(ChatEvent::Prompted(point)) => Some(point.clone()),
        _ => None,
    });
    (
        answer,
        point.unwrap_or_else(|| unreachable!("no point to rewind to: {turn:?}")),
    )
}

fn rewinds_to(chat: &AcpChat, events: &Receiver<LiveEvent>, point: RewindPoint) -> ResumeId {
    chat.order(Order::Rewind(RewindRequest {
        point,
        scope: RewindScope::Conversation,
        home: None,
    }));
    let outcome = next_until(events, |event| matches!(event, LiveEvent::Rewound(_)));
    assert!(
        matches!(
            outcome.last(),
            Some(LiveEvent::Rewound(Ok(Rewound::InPlace)))
        ),
        "{outcome:?}"
    );
    outcome
        .into_iter()
        .find_map(|event| match event {
            LiveEvent::Chat(ChatEvent::Session(session)) => Some(session),
            _ => None,
        })
        .unwrap_or_else(|| unreachable!("the branch has its own session"))
}

#[test]
#[ignore = "runs the real Antigravity CLI and five model turns"]
fn antigravity_forgets_what_a_rewind_drops_and_a_fork_remembers_the_rest() {
    let cwd = std::env::temp_dir().join(format!("krad-agy-rewind-{}", std::process::id()));
    std::fs::create_dir_all(&cwd)
        .unwrap_or_else(|error| unreachable!("no scratch folder: {error}"));
    let (chat, events) = antigravity(&cwd, None, &fresh());
    let list = "List every fruit I have named so far, only the names, without any tools.";
    said(&chat, &events, "I name a fruit: mango. Answer only ok.");
    let (_, second) = said(&chat, &events, "I name a fruit: papaya. Answer only ok.");
    rewinds_to(&chat, &events, second);
    let (answer, third) = said(&chat, &events, list);
    let answer = answer.to_lowercase();
    assert!(
        answer.contains("mango") && !answer.contains("papaya"),
        "{answer}"
    );
    let session = rewinds_to(&chat, &events, third);
    said(&chat, &events, "I name a fruit: cherry. Answer only ok.");
    chat.stop();
    let (fork, events) = antigravity(&cwd, None, &LiveSession::Fork(session));
    let (answer, _) = said(&fork, &events, list);
    let answer = answer.to_lowercase();
    assert!(
        answer.contains("mango") && answer.contains("cherry") && !answer.contains("papaya"),
        "{answer}"
    );
    fork.stop();
}

fn is_over(event: &LiveEvent) -> bool {
    matches!(
        event,
        LiveEvent::Ask(_) | LiveEvent::Chat(ChatEvent::Done | ChatEvent::Error(_))
    )
}

fn proposed(events: &Receiver<LiveEvent>) -> (Box<crate::live::control::ToolAsk>, String) {
    match next_until(events, is_over).pop() {
        Some(LiveEvent::Ask(ask)) => match ask.kind.clone() {
            AskKind::Plan { plan } => (ask, plan),
            other => unreachable!("expected a plan, got {other:?}"),
        },
        other => unreachable!("expected a plan, got {other:?}"),
    }
}

#[test]
#[ignore = "runs the real Antigravity CLI and three model turns"]
fn antigravity_proposes_a_plan_revises_it_and_carries_it_out_once_approved() {
    let cwd = std::env::temp_dir().join(format!("krad-agy-live-{}", std::process::id()));
    std::fs::create_dir_all(&cwd)
        .unwrap_or_else(|error| unreachable!("no scratch folder: {error}"));
    let (chat, events) = antigravity(&cwd, Some("plan"), &fresh());
    chat.order(Order::Send(Prompt::from(
        "Plan in 3 short steps how to add hello.txt saying hi. Explore nothing.",
    )));
    let (ask, plan) = proposed(&events);
    assert!(plan.contains("hello.txt"), "{plan}");
    let message = "The file must be called bye.txt. Update the plan.".to_owned();
    chat.order(Order::Answer(ask, AskAnswer::Deny { message }));
    let (ask, plan) = proposed(&events);
    assert!(plan.contains("bye.txt"), "{plan}");
    let mode = PermissionMode::AcceptEdits;
    chat.order(Order::Answer(ask, AskAnswer::ApprovePlan { mode }));
    let turn = next_until(&events, is_over);
    assert!(
        matches!(turn.last(), Some(LiveEvent::Chat(ChatEvent::Done))),
        "{turn:?}"
    );
    assert!(cwd.join("bye.txt").exists());
    chat.stop();
}

#[test]
#[ignore = "runs the real Antigravity CLI and three model turns"]
fn antigravity_hears_a_message_mid_turn_and_rewinds_to_it() {
    let cwd = std::env::temp_dir().join(format!("krad-agy-steer-{}", std::process::id()));
    std::fs::create_dir_all(&cwd)
        .unwrap_or_else(|error| unreachable!("no scratch folder: {error}"));
    let (chat, events) = antigravity(&cwd, None, &fresh());
    chat.order(Order::Send(Prompt::from(
        "My fruit is mango. Without tools, count from 1 to 60 in words, one per line.",
    )));
    next_until(&events, |event| {
        matches!(event, LiveEvent::Chat(ChatEvent::TextDelta(_)))
    });
    chat.order(Order::Send(Prompt::from(
        "Stop counting. My vegetable is leek. Say DONE.",
    )));
    let mut turn = next_until(&events, is_over);
    turn.extend(next_until(&events, is_over));
    assert!(
        matches!(turn.last(), Some(LiveEvent::Chat(ChatEvent::Done))),
        "{turn:?}"
    );
    let point = turn.iter().find_map(|event| match event {
        LiveEvent::Chat(ChatEvent::Prompted(point)) => Some(point.clone()),
        _ => None,
    });
    let point = point.unwrap_or_else(|| unreachable!("no point to rewind to: {turn:?}"));
    rewinds_to(&chat, &events, point);
    let (answer, _) = said(
        &chat,
        &events,
        "Without tools: which fruit and which vegetable did I name? Say none if I did not.",
    );
    let answer = answer.to_lowercase();
    assert!(
        answer.contains("mango") && !answer.contains("leek"),
        "{answer}"
    );
    chat.stop();
}

#[test]
#[ignore = "runs the real Antigravity CLI and two model turns"]
fn antigravity_follows_the_permission_of_the_selector() {
    let cwd = std::env::temp_dir().join(format!("krad-agy-permission-{}", std::process::id()));
    std::fs::create_dir_all(&cwd)
        .unwrap_or_else(|error| unreachable!("no scratch folder: {error}"));
    let plan = Some(PermissionMode::Plan);
    let (chat, events) = antigravity_permitted(&cwd, None, plan, &fresh());
    chat.order(Order::Send(Prompt::from(
        "Plan in 3 short steps how to add hello.txt saying hi. Explore nothing.",
    )));
    let (_, plan) = proposed(&events);
    assert!(plan.contains("hello.txt"), "{plan}");
    chat.stop();
    let (chat, events) = antigravity_permitted(&cwd, None, None, &fresh());
    chat.order(Order::Mode(PermissionMode::AcceptEdits));
    chat.order(Order::Send(Prompt::from(
        "Create the file direct.txt in this folder saying hi. Run no commands.",
    )));
    let turn = next_until(&events, is_over);
    assert!(
        matches!(turn.last(), Some(LiveEvent::Chat(ChatEvent::Done))),
        "{turn:?}"
    );
    assert!(cwd.join("direct.txt").exists());
    chat.stop();
}

#[test]
#[ignore = "runs the real Command Code CLI and one model turn"]
fn command_code_asks_a_question_in_plan_mode_and_hears_the_answer() {
    let cwd = std::env::temp_dir().join(format!("krad-cmd-question-{}", std::process::id()));
    std::fs::create_dir_all(&cwd)
        .unwrap_or_else(|error| unreachable!("no scratch folder: {error}"));
    let (sender, events) = channel();
    let chat = spawn_acp(
        AcpConfig {
            runner: Runner::Native(PathBuf::from(COMMAND_CODE)),
            agent: built_in(COMMAND_CODE_ID),
            cwd,
            mcp: Vec::new(),
            bus_vars: BusVars::default(),
            buffers: Arc::new(NoBuffers),
            model: None,
            wanted: AcpWanted::default(),
            permission: Some(PermissionMode::Plan),
            system_prompt: None,
            trusted_commands: Vec::new(),
            import_history: false,
        },
        &fresh(),
        move |event| drop(sender.send(event)),
    );
    chat.order(Order::Send(Prompt::from(
        "Call the ask_user_question tool once to ask me: teal or crimson? Then reply only with the colour I picked, without a plan.",
    )));
    let ask = match next_until(&events, is_over).pop() {
        Some(LiveEvent::Ask(ask)) => ask,
        other => unreachable!("expected a question, got {other:?}"),
    };
    let AskKind::Questions(questions) = &ask.kind else {
        unreachable!("expected a question, got {:?}", ask.kind);
    };
    let picked = questions[0]
        .options
        .iter()
        .find(|option| option.label.to_lowercase().contains("crimson"))
        .unwrap_or_else(|| unreachable!("crimson was not offered: {questions:?}"));
    let answers = vec![krad_domain::PickedAnswer {
        question: questions[0].text.clone(),
        labels: vec![picked.label.clone()],
    }];
    chat.order(Order::Answer(ask, AskAnswer::Answers(answers)));
    let turn = next_until(&events, is_over);
    let answer: String = turn
        .iter()
        .filter_map(|event| match event {
            LiveEvent::Chat(ChatEvent::TextDelta(text)) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(answer.to_lowercase().contains("crimson"), "{turn:?}");
    chat.stop();
}
