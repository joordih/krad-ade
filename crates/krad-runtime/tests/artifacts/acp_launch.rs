use futures::executor::block_on;
use krad_chat::acp::OpenBuffers;
use krad_chat::{new_session_id, AcpConfig, AcpWanted, BusVars, LiveSession, Runner};
use krad_domain::{
    AcpAgent, AcpAgentStart, AgentPreset, Artifacts, CodeTools, ExtensionTools, Host, Prompt,
    Settings,
};
use krad_host::HostLink;
use krad_protocol::{AgentRef, ChatCommand, Command, Reply};
use krad_runtime::{ChatBrief, ChatLaunch, ChatPlace, ChatStart, PreparedLaunch};
use std::collections::HashMap;
use std::error::Error;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{chat, chat_opened, started_with, Scratch, PROMPT};

const ACP_AGENT: &str = "tests/fixtures/fake-harness/acp-agent";
const ACP_PROGRAM: &str = "acp-agent";
const ACP_SESSION_FILE_VAR: &str = "KRAD_TEST_ARGV_FILE";
const ACP_SESSION_METHOD: &str = "session/new";
const KRAD_CODE_SERVER: &str = "krad_code";
const ACP_WAIT: Duration = Duration::from_secs(10);
const ACP_POLL: Duration = Duration::from_millis(20);
const NO_ACP_SESSION: &str = "the fake ACP agent logged no session";
const NO_AGENT_ID: &str = "the fake agent id is valid";

struct NoBuffers;

impl OpenBuffers for NoBuffers {
    fn unsaved_text(&self, _: &Path) -> Option<String> {
        None
    }

    fn written(&self, _: &Path, _: &str) {}
}

fn acp_start(cwd: &Path) -> Result<ChatStart, Box<dyn Error>> {
    let agent = AcpAgent {
        id: "fake".parse().map_err(|_| NO_AGENT_ID)?,
        name: "Fake".to_owned(),
        program: ACP_PROGRAM.to_owned(),
        args: Vec::new(),
        env: Vec::new(),
        terminal: None,
    };
    let config = AcpConfig {
        runner: Runner::Native(Path::new(env!("CARGO_MANIFEST_DIR")).join(ACP_AGENT)),
        agent: AcpAgentStart {
            agent: agent.clone(),
            secrets: HashMap::new(),
        },
        cwd: cwd.to_path_buf(),
        mcp: Vec::new(),
        bus_vars: BusVars::default(),
        buffers: Arc::new(NoBuffers),
        model: None,
        wanted: AcpWanted::default(),
        system_prompt: None,
        trusted_commands: Vec::new(),
    };
    Ok(ChatStart {
        harness: AgentPreset::Acp(agent.id),
        brief: ChatBrief::default(),
        prepared: Some(PreparedLaunch {
            launch: ChatLaunch::Acp(Box::new(config)),
            place: ChatPlace {
                host: Host::Local,
                link: HostLink::Local,
                root: None,
                cloud: None,
            },
        }),
        session: LiveSession::Start(new_session_id()),
        messages: Vec::new(),
        queued: Vec::new(),
        notices: Vec::new(),
    })
}

fn asked_prompt(id: &AgentRef) -> Command {
    Command::Chat(ChatCommand::Send {
        chat: id.clone(),
        prompt: Prompt::from(PROMPT),
    })
}

fn launched_session(settings: Settings, name: &str) -> Result<String, Box<dyn Error>> {
    let scratch = Scratch::new(name);
    std::fs::create_dir_all(&scratch.0)?;
    let session_file = scratch.0.join("acp-session");
    std::env::set_var(ACP_SESSION_FILE_VAR, &session_file);
    let runtime = started_with(&scratch, settings)?;
    let mut events = runtime.subscribe();
    let id = chat();
    runtime.open_chat(id.clone(), acp_start(&scratch.0)?);
    assert_eq!(
        block_on(runtime.send(runtime.next_request(), asked_prompt(&id)))?,
        Reply::Accepted
    );
    chat_opened(&mut events)?;
    let deadline = Instant::now() + ACP_WAIT;
    loop {
        let logged = std::fs::read_to_string(&session_file).unwrap_or_default();
        if logged.contains(ACP_SESSION_METHOD) {
            return Ok(logged);
        }
        if Instant::now() > deadline {
            return Err(NO_ACP_SESSION.into());
        }
        std::thread::sleep(ACP_POLL);
    }
}

#[test]
fn a_chat_with_only_artifacts_on_is_launched_with_the_code_tools_server() -> super::TestResult {
    let with_artifacts = Settings {
        artifacts: Artifacts::On,
        code_tools: CodeTools::Off,
        extension_tools: ExtensionTools::Off,
        ..Settings::default()
    };
    let logged = launched_session(with_artifacts, "tools-on")?;
    assert!(logged.contains(KRAD_CODE_SERVER), "{logged}");
    let without_any = Settings {
        artifacts: Artifacts::Off,
        code_tools: CodeTools::Off,
        extension_tools: ExtensionTools::Off,
        ..Settings::default()
    };
    let logged = launched_session(without_any, "tools-off")?;
    assert!(!logged.contains(KRAD_CODE_SERVER), "{logged}");
    Ok(())
}
