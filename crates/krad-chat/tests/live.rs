use krad_chat::{
    claude_conversation_file, new_session_id, start_chat, BusVars, ChatBackend, ChatEvent,
    LiveConfig, LiveEvent, LiveSession, ResumeRefused, RewindPoint, RewindRequest, RewindScope,
    Rewound, Runner,
};
use krad_domain::ModelId;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

const PROGRAM: &str = "claude";
const MODEL: &str = "haiku";
const PROMPT: &str = "Reply with exactly: pong";
const EXPECTED: &str = "pong";
const RECALL_PROMPT: &str = "What exact word did you reply with before? Reply with that word only.";
const TIMEOUT: Duration = Duration::from_mins(2);
const LONG_PROMPT: &str =
    "Without tools, write a Markdown table of eight planets with two columns, then one paragraph.";
const SECOND_PROMPT: &str = "Reply with exactly: ping";
const EDITED_PROMPT: &str = "Reply with exactly: pang";
const HOME_VAR: &str = "HOME";
const EXTENSIONS: [&str; 3] = ["", ".exe", ".cmd"];

fn find(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .flat_map(|dir| EXTENSIONS.map(|extension| dir.join(format!("{program}{extension}"))))
        .find(|candidate| candidate.is_file())
}

fn answer(receiver: &Receiver<ChatEvent>) -> String {
    let mut answer = String::new();
    while let Ok(event) = receiver.recv_timeout(TIMEOUT) {
        match event {
            ChatEvent::Text(text) | ChatEvent::TextDelta(text) => answer.push_str(&text),
            ChatEvent::Tool(_)
            | ChatEvent::ToolUpdated(_)
            | ChatEvent::Edited { .. }
            | ChatEvent::ToolOutput { .. }
            | ChatEvent::Checklist(_)
            | ChatEvent::Prompted(_)
            | ChatEvent::TurnStarted
            | ChatEvent::Thinking(_)
            | ChatEvent::Session(_)
            | ChatEvent::Model(_)
            | ChatEvent::PermissionMode(_)
            | ChatEvent::ContextTokens(_)
            | ChatEvent::ContextWindow(_)
            | ChatEvent::ContextSources(_) => {}
            ChatEvent::Done => break,
            ChatEvent::Error(error) => {
                assert!(error.is_empty(), "the answer failed: {error}");
                break;
            }
        }
    }
    answer
}

#[test]
#[ignore = "runs the real claude CLI"]
fn a_live_claude_answers_and_resumes_its_conversation() {
    let Some(program) = find(PROGRAM) else {
        unreachable!("{PROGRAM} must be on PATH to run this test");
    };
    let config = LiveConfig {
        runner: Runner::Native(program),
        model: ModelId::parse(MODEL),
        cwd: std::env::temp_dir(),
        system_prompt: None,
        effort: None,
        permission_mode: None,
        bus_vars: BusVars::default(),
        tools_cli: None,
        usage_budget: std::sync::Arc::default(),
    };
    let id = new_session_id();
    let (sender, receiver) = channel();
    let start = LiveSession::Start(id.clone());
    let live = start_chat(ChatBackend::Claude(config.clone()), &start, move |event| {
        if let LiveEvent::Chat(event) = event {
            sender.send(event).unwrap_or_default();
        }
    });
    let Ok(live) = live else {
        unreachable!("the live chat starts");
    };
    live.send(PROMPT);
    assert!(answer(&receiver).contains(EXPECTED));
    drop(live);
    let (sender, receiver) = channel();
    let resumed = start_chat(
        ChatBackend::Claude(config),
        &LiveSession::Resume(id),
        move |event| {
            if let LiveEvent::Chat(event) = event {
                sender.send(event).unwrap_or_default();
            }
        },
    );
    let Ok(resumed) = resumed else {
        unreachable!("the live chat resumes");
    };
    resumed.send(RECALL_PROMPT);
    assert!(answer(&receiver).to_lowercase().contains(EXPECTED));
}

#[test]
#[ignore = "runs the real claude CLI"]
fn claude_lists_its_models_without_a_turn() {
    let Some(program) = find(PROGRAM) else {
        unreachable!("{PROGRAM} must be on PATH to run this test");
    };
    let models = krad_chat::claude_models(&Runner::Native(program), &std::env::temp_dir());
    assert!(models.is_ok_and(|models| !models.is_empty()));
}

fn turn(receiver: &Receiver<LiveEvent>) -> Vec<LiveEvent> {
    let mut seen = Vec::new();
    while let Ok(event) = receiver.recv_timeout(TIMEOUT) {
        let done = matches!(
            event,
            LiveEvent::Chat(ChatEvent::Done | ChatEvent::Error(_))
                | LiveEvent::Rewound(_)
                | LiveEvent::Refused(_)
        );
        seen.push(event);
        if done {
            break;
        }
    }
    seen
}

fn prompted(events: &[LiveEvent]) -> Option<RewindPoint> {
    events.iter().find_map(|event| match event {
        LiveEvent::Chat(ChatEvent::Prompted(point)) => Some(point.clone()),
        _ => None,
    })
}

#[test]
#[ignore = "runs the real claude CLI"]
fn a_live_claude_rewinds_to_an_edited_last_prompt() {
    let Some(program) = find(PROGRAM) else {
        unreachable!("{PROGRAM} must be on PATH to run this test");
    };
    let config = LiveConfig {
        runner: Runner::Native(program),
        model: ModelId::parse(MODEL),
        cwd: std::env::temp_dir(),
        system_prompt: None,
        effort: None,
        permission_mode: None,
        bus_vars: BusVars::default(),
        tools_cli: None,
        usage_budget: std::sync::Arc::default(),
    };
    let spawn = |session: &LiveSession| {
        let (sender, receiver) = channel();
        let live = start_chat(ChatBackend::Claude(config.clone()), session, move |event| {
            sender.send(event).unwrap_or_default();
        });
        let Ok(live) = live else {
            unreachable!("the live chat starts");
        };
        (live, receiver)
    };
    let (live, receiver) = spawn(&LiveSession::Start(new_session_id()));
    live.send(PROMPT);
    let first = turn(&receiver);
    live.send(SECOND_PROMPT);
    let second = turn(&receiver);
    let Some(point) = prompted(&second) else {
        unreachable!("a sent prompt carries its uuid: {second:?}");
    };
    let RewindPoint::Message(prompt) = point.clone() else {
        unreachable!("a Claude Code prompt is a message");
    };
    assert_ne!(prompted(&first), Some(point.clone()));
    live.rewind(RewindRequest {
        point,
        scope: RewindScope::Conversation,
        home: std::env::var_os(HOME_VAR).map(PathBuf::from),
    });
    let rewound = turn(&receiver);
    let Some(LiveEvent::Rewound(Ok(Rewound::Restart(LiveSession::Cut(cut))))) = rewound.last()
    else {
        unreachable!("the last prompt is cut back: {rewound:?}");
    };
    assert_eq!(cut.drops.as_ref(), Some(&prompt));
    let cut = cut.clone();
    drop(live);
    let (again, receiver) = spawn(&LiveSession::Cut(cut));
    again.send(EDITED_PROMPT);
    let edited = turn(&receiver);
    assert!(
        !edited
            .iter()
            .any(|event| matches!(event, LiveEvent::Refused(ResumeRefused::TurnNotDropped(_)))),
        "{edited:?}"
    );
    let Some(copy) = edited.iter().find_map(|event| match event {
        LiveEvent::Chat(ChatEvent::Session(id)) => Some(id.clone()),
        _ => None,
    }) else {
        unreachable!("the cut copy reports its session: {edited:?}");
    };
    let file = std::env::var_os(HOME_VAR).and_then(|home| {
        claude_conversation_file(&krad_host::HostLink::Local, Path::new(&home), &copy)
    });
    let kept = file
        .and_then(|file| std::fs::read_to_string(file).ok())
        .unwrap_or_default();
    assert!(kept.contains(PROMPT), "the first exchange stays");
    assert!(!kept.contains(SECOND_PROMPT), "the edited prompt is gone");
    assert!(kept.contains(EDITED_PROMPT), "the edit takes its place");
}

#[test]
#[ignore = "runs the real claude CLI"]
fn a_live_claude_writes_its_answer_in_pieces() {
    let Some(program) = find(PROGRAM) else {
        unreachable!("{PROGRAM} must be on PATH to run this test");
    };
    let config = LiveConfig {
        runner: Runner::Native(program),
        model: ModelId::parse(MODEL),
        cwd: std::env::temp_dir(),
        system_prompt: None,
        effort: None,
        permission_mode: None,
        bus_vars: BusVars::default(),
        tools_cli: None,
        usage_budget: std::sync::Arc::default(),
    };
    let (sender, receiver) = channel();
    let session = LiveSession::Start(new_session_id());
    let live = start_chat(ChatBackend::Claude(config), &session, move |event| {
        sender.send(event).unwrap_or_default();
    });
    let Ok(live) = live else {
        unreachable!("the live chat starts");
    };
    live.send(LONG_PROMPT);
    let events = turn(&receiver);
    let blocks = events
        .iter()
        .filter(|event| matches!(event, LiveEvent::Chat(ChatEvent::Text(_))))
        .count();
    let pieces = events
        .iter()
        .filter(|event| matches!(event, LiveEvent::Chat(ChatEvent::TextDelta(_))))
        .count();
    assert_eq!(blocks, 1, "the whole block is not repeated: {events:?}");
    assert!(pieces > 1, "{events:?}");
}
