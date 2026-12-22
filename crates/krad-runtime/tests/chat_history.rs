#![cfg(unix)]

#[path = "support/chats.rs"]
mod chat_support;

use chat_support::{
    chat, claude_start, fake_runner, start_runtime, Ask as _, ChatFeed, TestResult, CLAUDE_HARNESS,
};
use futures::executor::block_on;
use krad_chat::{new_session_id, LiveSession};
use krad_domain::{AgentPreset, ChatChoice, ChatOpener, EnvironmentData, Prompt, Speaker};
use krad_protocol::{Answer, ChatCommand, ChatMirror, Command, ErrorCode, EventKind, Reply};
use krad_runtime::{ChatHandoff, Runtime, RuntimeSetup};
use std::path::PathBuf;

const HOME_VAR: &str = "HOME";
const PROJECTS: &str = ".claude/projects/fake-project";
const RECORDED_TURN: &str = "../krad-chat/tests/fixtures/fake-harness/claude-turn.jsonl";
const FIRST_QUESTION: &str = "Where does it start?";
const FIRST_ANSWER: &str = "In the reader.";
const PADDING_BYTES: usize = 2 * 1024 * 1024 + 4096;
const PAGE: usize = 64;

struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

fn line(kind: &str, role: &str, text: &str) -> String {
    format!(
        r#"{{"type":"{kind}","message":{{"role":"{role}","content":[{{"type":"text","text":"{text}"}}]}}}}"#
    )
}

fn long_conversation() -> Result<String, Box<dyn std::error::Error>> {
    let recorded =
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(RECORDED_TURN))?;
    let padding = format!(
        r#"{{"type":"summary","summary":"{}"}}"#,
        "x".repeat(PADDING_BYTES)
    );
    Ok([
        line("user", "user", FIRST_QUESTION),
        line("assistant", "assistant", FIRST_ANSWER),
        padding,
        recorded,
    ]
    .join("\n"))
}

#[test]
fn a_long_history_opens_at_its_tail_and_pages_in_the_start_with_its_origin() -> TestResult {
    let home = Home(std::env::temp_dir().join(format!("krad-chat-earlier-{}", std::process::id())));
    std::fs::create_dir_all(home.0.join(PROJECTS))?;
    std::env::set_var(HOME_VAR, &home.0);
    let resume = new_session_id();
    let conversation = home
        .0
        .join(PROJECTS)
        .join(format!("{}.jsonl", resume.as_str()));
    std::fs::write(conversation, long_conversation()?)?;

    let runtime = start_runtime()?;
    let mut feed = ChatFeed::follow(&runtime)?;
    let id = chat(21);
    runtime.open_chat(
        id.clone(),
        claude_start(
            fake_runner(CLAUDE_HARNESS),
            LiveSession::Resume(resume.clone()),
        ),
    );
    feed.until(|event| matches!(event, EventKind::ChatOpened { .. }))?;
    feed.until_chat(&id, |mirror| {
        mirror.messages.len() == 2 && mirror.state.earlier
    })?;
    assert_eq!(feed.mirror(&id)?.state.origin, None);
    let show = Command::Chat(ChatCommand::ShowEarlier { chat: id.clone() });
    assert_eq!(runtime.send_now(show.clone())?, Reply::Accepted);
    feed.until_chat(&id, |mirror| !mirror.state.earlier)?;
    assert!(feed.saw(|event| matches!(event, EventKind::ChatMessagesPrepended { count: 2, .. })));
    let mut mirror = feed.mirror(&id)?;
    assert_eq!((mirror.from, mirror.len()), (2, 4));
    let request = runtime.next_request();
    let page = Command::Chat(ChatCommand::Page {
        chat: id.clone(),
        before: mirror.from,
        count: PAGE,
    });
    let (reply, answer) = runtime.send_asking(request, page);
    assert_eq!(block_on(reply)?, Reply::Accepted);
    let Answer::ChatPage(page) = block_on(answer)? else {
        return Err("not a page".into());
    };
    mirror.prepend(page);
    let said: Vec<(Speaker, &str)> = mirror
        .messages
        .iter()
        .map(|message| (message.speaker, message.text.as_str()))
        .collect();
    assert_eq!(
        said[..2],
        [
            (Speaker::User, FIRST_QUESTION),
            (Speaker::Assistant, FIRST_ANSWER)
        ]
    );
    assert_eq!(ChatMirror::from(runtime.chat_snapshot(&id)?), mirror);
    let origin = mirror.state.origin.ok_or("no origin")?;
    assert_eq!(origin.opener, ChatOpener::User);
    assert!(origin.started.is_some());
    assert!(matches!(
        runtime.send_now(show.clone())?,
        Reply::Refused {
            code: ErrorCode::NotFound,
            ..
        }
    ));
    handoff_before_paging(&home, LiveSession::Resume(resume))
}

// Share the disposable HOME and transcript with the uninterrupted read above.
fn handoff_before_paging(home: &Home, session: LiveSession) -> TestResult {
    let id = chat(22);
    let mut env = EnvironmentData::empty(id.environment.clone());
    let group = env.add_group(home.0.clone(), None);
    env.nodes.push(serde_json::from_value(serde_json::json!({
        "id": id.terminal.0, "title": "continued", "state": "Idle", "group": group.0,
        "kind": "Chat", "harness": "ClaudeCode",
    }))?);
    env.enter_sessions();
    let mut setup = RuntimeSetup::default();
    setup.environments.state.environments.push(env);
    let codex = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../krad-chat/tests/fixtures/fake-harness/codex")
        .canonicalize()?;
    setup
        .settings
        .settings
        .harness_commands
        .insert(AgentPreset::Codex, codex.to_string_lossy().into_owned());
    let runtime = Runtime::start(setup)?;
    let mut feed = ChatFeed::follow(&runtime)?;
    runtime.open_chat(
        id.clone(),
        claude_start(fake_runner(CLAUDE_HARNESS), session),
    );
    feed.until_chat(&id, |c| c.len() == 2 && c.state.earlier)?;
    let original = feed.mirror(&id)?;
    let reply = block_on(runtime.handoff(ChatHandoff {
        chat: id.clone(),
        source: AgentPreset::ClaudeCode,
        target: AgentPreset::Codex,
        expected_len: 2,
        choice: ChatChoice::default(),
        prompt: Prompt::new("Continue", vec![]),
    }))?;
    assert_eq!(reply, Reply::Accepted);
    feed.until_chat(&id, |c| c.state.harness == AgentPreset::Codex)?;
    assert!(runtime.chat_snapshot(&id)?.state.earlier);
    feed.until_chat(&id, |c| {
        c.len() == 4
            && !c.state.working
            && c.state.queued.is_empty()
            && c.messages
                .last()
                .is_some_and(|m| !m.running && m.text.contains("Two tabs rotate"))
    })?;
    let switched = feed.mirror(&id)?;
    assert_eq!(switched.messages[..2], original.messages[..]);
    assert_eq!(switched, ChatMirror::from(runtime.chat_snapshot(&id)?));
    assert_eq!(
        runtime.send_now(Command::Chat(ChatCommand::ShowEarlier { chat: id.clone() }))?,
        Reply::Accepted
    );
    feed.until_chat(&id, |c| !c.state.earlier)?;
    let loaded = feed.mirror(&id)?;
    assert_eq!((loaded.from, loaded.len()), (2, 6));
    assert_eq!(loaded.messages, switched.messages);
    assert_eq!(
        loaded.state.origin.ok_or("no original opener")?.opener,
        ChatOpener::User
    );
    assert_eq!(loaded.state.harness, AgentPreset::Codex);
    Ok(())
}
