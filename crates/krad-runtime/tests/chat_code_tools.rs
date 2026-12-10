#![cfg(unix)]

use futures::executor::block_on;
use krad_chat::{new_session_id, LiveSession};
use krad_domain::{
    AgentPreset, Artifacts, CodeTools, EnvironmentData, EnvironmentName, ExtensionTools, Prompt,
    RuntimeState, Settings, TerminalGroup, TerminalId, TerminalNode, CLAUDE_MCP_CONFIG_FLAG,
    CODE_TOOLS_SERVER,
};
use krad_protocol::{AgentRef, ChatCommand, Command, Reply};
use krad_runtime::{
    BusSetup, ChatBrief, ChatStart, EnvironmentsSetup, Runtime, RuntimeHandle, RuntimeSetup,
    SettingsSetup,
};
use krad_store::ArtifactFiles;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

type TestResult = Result<(), Box<dyn Error>>;

const ENVIRONMENT: &str = "main";
const CALLER: u64 = 1;
const PROMPT: &str = "Chart the signups";
const ARGV_HARNESS: &str = "tests/fixtures/fake-harness/claude-argv";
const ARGV_FILE_VAR: &str = "KRAD_TEST_ARGV_FILE";
const WAIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(20);
const NO_ARGV: &str = "the fake Claude logged no argv";

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Result<Self, std::io::Error> {
        let dir = std::env::temp_dir().join(format!(
            "krad-runtime-chat-tools-{name}-{}",
            std::process::id()
        ));
        std::fs::remove_dir_all(&dir).unwrap_or_default();
        std::fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap_or_default();
    }
}

fn environment(root: &Path) -> Result<EnvironmentData, serde_json::Error> {
    let mut data = EnvironmentData::empty(EnvironmentName::new(ENVIRONMENT.to_owned()));
    let group = TerminalGroup {
        id: krad_domain::GroupId(1),
        name: "work".to_owned(),
        root: root.to_path_buf(),
        worktree: None,
        activation: krad_domain::GroupActivation::default(),
    };
    data.groups.push(group);
    let node: TerminalNode = serde_json::from_value(serde_json::json!({
        "id": CALLER,
        "title": "chat",
        "state": "Idle",
        "kind": "Chat",
        "group": 1,
    }))?;
    data.nodes.push(node);
    data.enter_sessions();
    Ok(data)
}

fn chat() -> AgentRef {
    AgentRef {
        environment: EnvironmentName::new(ENVIRONMENT.to_owned()),
        terminal: TerminalId(CALLER),
    }
}

fn settings_with(program: &str, artifacts: Artifacts) -> Settings {
    let mut settings = Settings {
        artifacts,
        code_tools: CodeTools::Off,
        extension_tools: ExtensionTools::Off,
        ..Settings::default()
    };
    settings
        .harness_commands
        .insert(AgentPreset::ClaudeCode, program.to_owned());
    settings
}

fn started(scratch: &Scratch, settings: Settings) -> Result<RuntimeHandle, Box<dyn Error>> {
    Ok(Runtime::start(RuntimeSetup {
        bus: Some(BusSetup::default()),
        artifacts: Some(ArtifactFiles::new(&scratch.0)),
        environments: EnvironmentsSetup {
            state: RuntimeState {
                environments: vec![environment(&scratch.0)?],
                ..RuntimeState::default()
            },
            file: None,
        },
        settings: SettingsSetup {
            settings,
            file: None,
        },
        ..RuntimeSetup::default()
    })?)
}

fn send() -> Command {
    Command::Chat(ChatCommand::Send {
        chat: chat(),
        prompt: Prompt::from(PROMPT),
    })
}

fn launched_argv(artifacts: Artifacts, name: &str) -> Result<String, Box<dyn Error>> {
    let scratch = Scratch::new(name)?;
    let argv_file = scratch.0.join("argv");
    std::env::set_var(ARGV_FILE_VAR, &argv_file);
    let program = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(ARGV_HARNESS)
        .canonicalize()?;
    let settings = settings_with(&program.to_string_lossy(), artifacts);
    let runtime = started(&scratch, settings)?;
    runtime.open_chat(
        chat(),
        ChatStart {
            harness: AgentPreset::ClaudeCode,
            brief: ChatBrief::default(),
            prepared: None,
            session: LiveSession::Start(new_session_id()),
            messages: Vec::new(),
            queued: Vec::new(),
            notices: Vec::new(),
        },
    );
    assert_eq!(
        block_on(runtime.send(runtime.next_request(), send()))?,
        Reply::Accepted
    );
    let deadline = Instant::now() + WAIT;
    loop {
        let logged = std::fs::read_to_string(&argv_file).unwrap_or_default();
        if !logged.is_empty() {
            return Ok(logged);
        }
        if Instant::now() > deadline {
            return Err(NO_ARGV.into());
        }
        std::thread::sleep(POLL);
    }
}

#[test]
fn a_live_chat_carries_the_code_tools_server_only_when_a_tool_is_on() -> TestResult {
    let with_artifacts = launched_argv(Artifacts::On, "tools-on")?;
    assert!(
        with_artifacts.contains(CLAUDE_MCP_CONFIG_FLAG),
        "{with_artifacts}"
    );
    assert!(
        with_artifacts.contains(CODE_TOOLS_SERVER),
        "{with_artifacts}"
    );

    let without_any = launched_argv(Artifacts::Off, "tools-off")?;
    assert!(!without_any.contains(CODE_TOOLS_SERVER), "{without_any}");
    Ok(())
}
