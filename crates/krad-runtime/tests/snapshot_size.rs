use futures::executor::block_on;
use krad_chat::{new_session_id, LiveSession};
use krad_domain::{
    AgentPreset, AgentState, ChatBookmarks, ChatCheckpoints, ChatChoice, ChatMessage, ChatUsage,
    EnvironmentData, EnvironmentName, NodeKind, RuntimeState, Speaker, TerminalId, TerminalMeta,
    TerminalNode, TextScale,
};
use krad_protocol::{write_frame, AgentRef, Feed, Frame, Message, Scope};
use krad_runtime::{ChatBrief, ChatStart, EnvironmentsSetup, Runtime, RuntimeHandle, RuntimeSetup};
use std::collections::HashMap;
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;
const BUSY_CHATS: u64 = 20;
const TURNS_PER_CHAT: usize = 64;
const TURN_TEXT_BYTES: usize = 4096;
const SCROLLBACK_LINES: usize = 5000;
const LINE_BYTES: usize = 80;
const CHAT_ID_OFFSET: u64 = 100;

fn terminal_node(id: u64) -> TerminalNode {
    TerminalNode {
        id: TerminalId(id),
        title: format!("term-{id}"),
        state: AgentState::Idle,
        harness: None,
        resume: None,
        group: None,
        text_scale: TextScale::default(),
        kind: NodeKind::Terminal,
        file: None,
        extension: None,
        artifact: None,
        bookmarks: ChatBookmarks::default(),
        written_artifacts: krad_domain::WrittenArtifacts::default(),
        usage: ChatUsage::default(),
        checkpoints: ChatCheckpoints::default(),
        choice: ChatChoice::default(),
        cloud: None,
    }
}

fn heavy_meta(scrollback_line: &str) -> TerminalMeta {
    TerminalMeta {
        cwd: "/tmp/work".to_owned(),
        scrollback: vec![scrollback_line.to_owned(); SCROLLBACK_LINES],
    }
}

fn seed_busy_chats(runtime: &RuntimeHandle, env: &EnvironmentName) {
    let body = "a".repeat(TURN_TEXT_BYTES);
    let messages: Vec<ChatMessage> = (0..TURNS_PER_CHAT)
        .map(|turn| {
            let speaker = if turn % 2 == 0 {
                Speaker::User
            } else {
                Speaker::Assistant
            };
            ChatMessage::new(speaker, body.clone())
        })
        .collect();
    for index in 1..=BUSY_CHATS {
        let chat = AgentRef {
            environment: env.clone(),
            terminal: TerminalId(CHAT_ID_OFFSET + index),
        };
        runtime.open_chat(
            chat,
            ChatStart {
                harness: AgentPreset::ClaudeCode,
                brief: ChatBrief::default(),
                prepared: None,
                session: LiveSession::Start(new_session_id()),
                messages: messages.clone(),
                queued: Vec::new(),
                notices: Vec::new(),
            },
        );
    }
}

#[test]
fn snapshot_with_heavy_chats_and_terminal_scrollback_fits_inside_frame_limit() -> TestResult {
    let env_name = EnvironmentName::new("main".to_owned());
    let line = "s".repeat(LINE_BYTES);
    let mut env = EnvironmentData::empty(env_name.clone());
    let mut meta = HashMap::new();
    for id in 1..=BUSY_CHATS {
        env.nodes.push(terminal_node(id));
        meta.insert(TerminalId(id), heavy_meta(&line));
    }
    env.meta = meta;

    let runtime = Runtime::start(RuntimeSetup {
        environments: EnvironmentsSetup {
            state: RuntimeState {
                environments: vec![env],
                ..RuntimeState::default()
            },
            file: None,
        },
        ..RuntimeSetup::default()
    })?;

    seed_busy_chats(&runtime, &env_name);

    let snapshot = block_on(runtime.snapshot(Scope::Runtime))?;
    for environment in &snapshot.environments {
        for terminal_meta in environment.meta.values() {
            assert_eq!(terminal_meta.scrollback, Vec::<String>::new());
        }
    }

    let frame = Frame::Message(Box::new(Message::Feed(Box::new(Feed::Snapshot(snapshot)))));
    let mut encoded = Vec::new();
    write_frame(&mut encoded, &frame)?;
    assert!(
        encoded.len() < MAX_FRAME_BYTES,
        "encoded snapshot frame {} exceeded {MAX_FRAME_BYTES} bytes",
        encoded.len()
    );
    Ok(())
}
