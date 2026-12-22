use super::worker::{lead_environment, main_environment, open_lead_chat, Folder};
use super::{TestResult, ENVIRONMENT, LEAD};
use futures::executor::block_on;
use krad_chat::new_session_id;
use krad_domain::{
    AgentPreset, AgentTool, AnswerPart, ChatMessage, EnvironmentName, PermissionMode, Prompt,
    RuntimeState, Speaker,
};
use krad_protocol::{AgentRef, ChatCommand, Command, Reply, Scope};
use krad_runtime::{BusSetup, EnvironmentsSetup, Runtime, RuntimeHandle, RuntimeSetup};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const BUILT_CLI: &str = "../../target/debug";
const ASKED: &str = "lanza un subagente con gpt 6 luna para que liste las crates que tiene el proyecto y luego tu dimelas";
const WAIT: Duration = Duration::from_mins(3);
const PAUSE: Duration = Duration::from_millis(500);
const CRATES: [&str; 2] = ["alpha-core", "beta-shell"];

fn project(root: &Path) -> TestResult {
    std::fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/*\"]\n",
    )?;
    for name in CRATES {
        let folder = root.join("crates").join(name);
        std::fs::create_dir_all(&folder)?;
        std::fs::write(
            folder.join("Cargo.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n"),
        )?;
    }
    Ok(())
}

fn runtime(root: &Path) -> Result<RuntimeHandle, Box<dyn Error>> {
    let cli_dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(BUILT_CLI)
        .canonicalize()?;
    let mut environment = lead_environment(root)?;
    environment.nodes[0].harness = Some(AgentPreset::ClaudeCode);
    Ok(Runtime::start(RuntimeSetup {
        bus: Some(BusSetup {
            cli_dir: Some(cli_dir),
            config_dir: None,
        }),
        environments: EnvironmentsSetup {
            state: RuntimeState {
                environments: vec![environment],
                ..RuntimeState::default()
            },
            file: None,
        },
        ..RuntimeSetup::default()
    })?)
}

fn conversation(
    runtime: &RuntimeHandle,
    chat: &AgentRef,
) -> Result<Vec<ChatMessage>, Box<dyn Error>> {
    Ok(block_on(runtime.snapshot(Scope::Runtime))?
        .chats
        .into_iter()
        .find(|summary| summary.tail.chat == *chat)
        .map_or_default(|summary| summary.tail.messages))
}

#[test]
#[ignore = "runs the real claude and codex CLIs"]
fn a_real_chat_starts_the_subagent_with_the_tool_and_answers_with_its_result() -> TestResult {
    let folder =
        Folder(std::env::temp_dir().join(format!("krad-real-{}", new_session_id().as_str())));
    std::fs::create_dir_all(&folder.0)?;
    project(&folder.0)?;
    let runtime = runtime(&folder.0)?;
    open_lead_chat(&runtime, PermissionMode::AcceptEdits)?;
    let chat = AgentRef {
        environment: EnvironmentName::new(ENVIRONMENT.to_owned()),
        terminal: LEAD,
    };
    let send = Command::Chat(ChatCommand::Send {
        chat: chat.clone(),
        prompt: Prompt::from(ASKED.to_owned()),
    });
    assert_eq!(
        block_on(runtime.send(runtime.next_request(), send))?,
        Reply::Accepted
    );
    let deadline = Instant::now() + WAIT;
    let answered = |messages: &[ChatMessage]| {
        messages.last().is_some_and(|message| {
            message.speaker == Speaker::Assistant
                && !message.running
                && CRATES.iter().all(|name| message.text.contains(name))
        })
    };
    let mut messages = conversation(&runtime, &chat)?;
    while !answered(&messages) && Instant::now() < deadline {
        std::thread::sleep(PAUSE);
        messages = conversation(&runtime, &chat)?;
    }
    assert!(answered(&messages), "{messages:#?}");
    let first = messages
        .iter()
        .flat_map(|message| &message.parts)
        .find(|part| !matches!(part, AnswerPart::Thinking(_)));
    let Some(AnswerPart::Tool(call)) = first else {
        return Err(format!("the chat spoke before it started the subagent: {messages:#?}").into());
    };
    assert_eq!(AgentTool::called(&call.name), Some(AgentTool::Spawn));
    let data = main_environment(&runtime)?;
    let worker = data
        .nodes
        .iter()
        .find(|node| node.id != LEAD)
        .ok_or("no subagent started")?;
    assert_eq!(worker.harness, Some(AgentPreset::Codex));
    let session = data
        .session_of(worker.id)
        .and_then(|session| data.session(session))
        .ok_or("the subagent has no session")?;
    assert_eq!(session.name, call.summary);
    Ok(())
}
