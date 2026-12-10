use futures::executor::block_on;
use futures::StreamExt as _;
use krad_agents::{call, Caller, ErrorCode as BusErrorCode, Request, Response, TerminalHandle};
use krad_chat::acp::OpenBuffers;
use krad_chat::{new_session_id, AcpConfig, AcpWanted, BusVars, LiveSession, Runner};
use krad_domain::agents_api::ArtifactToolOutcome;
use krad_domain::{
    AcpAgent, AcpAgentStart, AgentPreset, Artifacts, ChatMessage, ChatTurn, CodeTools,
    EnvironmentData, EnvironmentName, ExtensionTools, Host, Prompt, RuntimeState, Settings,
    Speaker, TerminalId, TerminalNode, TurnPrint,
};
use krad_host::HostLink;
use krad_protocol::{
    AgentRef, Answer, ArtifactChanged, ArtifactCommand, ArtifactId, ChatCommand, Command,
    EventKind, Feed, Reply, Scope,
};
use krad_runtime::{
    BusSetup, ChatBrief, ChatLaunch, ChatPlace, ChatStart, EnvironmentsSetup, EventReceiver,
    PreparedLaunch, Runtime, RuntimeHandle, RuntimeSetup, SettingsSetup,
};
use krad_store::ArtifactFiles;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

type TestResult = Result<(), Box<dyn Error>>;

const ENVIRONMENT: &str = "main";
const CALLER: u64 = 4;
const NO_BUS: &str = "the runtime serves no bus";
const FEED_ENDED: &str = "the feed ended";
const CATALOG: &str = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";
const PROMPT: &str = "Chart the signups";
const CHAT_TITLE: &str = "Chat";
const NO_ENVIRONMENT: &str = "the runtime keeps no such environment";
const NO_NODE: &str = "the runtime keeps no such node";
const ACP_AGENT: &str = "tests/fixtures/fake-harness/acp-agent";
const ACP_PROGRAM: &str = "acp-agent";
const ACP_SESSION_FILE_VAR: &str = "KRAD_TEST_ARGV_FILE";
const ACP_SESSION_METHOD: &str = "session/new";
const KRAD_CODE_SERVER: &str = "krad_code";
const ACP_WAIT: Duration = Duration::from_secs(10);
const ACP_POLL: Duration = Duration::from_millis(20);
const NO_ACP_SESSION: &str = "the fake ACP agent logged no session";
const NO_AGENT_ID: &str = "the fake agent id is valid";

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "krad-runtime-artifact-bus-{name}-{}",
            std::process::id()
        ));
        std::fs::remove_dir_all(&dir).unwrap_or_default();
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap_or_default();
    }
}

fn chat_environment() -> Result<EnvironmentData, Box<dyn Error>> {
    let mut data = EnvironmentData::empty(EnvironmentName::new(ENVIRONMENT.to_owned()));
    let node: TerminalNode = serde_json::from_value(json!({
        "id": CALLER,
        "title": CHAT_TITLE,
        "state": "Idle",
        "kind": "Chat"
    }))?;
    data.nodes.push(node);
    Ok(data)
}

fn chat() -> AgentRef {
    AgentRef {
        environment: EnvironmentName::new(ENVIRONMENT.to_owned()),
        terminal: TerminalId(CALLER),
    }
}

fn asking_start() -> ChatStart {
    ChatStart {
        harness: AgentPreset::ClaudeCode,
        brief: ChatBrief::default(),
        prepared: None,
        session: LiveSession::Start(new_session_id()),
        messages: vec![ChatMessage::new(Speaker::User, PROMPT.to_owned())],
        queued: Vec::new(),
        notices: Vec::new(),
    }
}

fn started(scratch: &Scratch, artifacts: Artifacts) -> Result<RuntimeHandle, Box<dyn Error>> {
    started_with(
        scratch,
        Settings {
            artifacts,
            ..Settings::default()
        },
    )
}

fn started_with(scratch: &Scratch, settings: Settings) -> Result<RuntimeHandle, Box<dyn Error>> {
    started_in(scratch, settings, chat_environment()?)
}

fn started_in(
    scratch: &Scratch,
    settings: Settings,
    environment: EnvironmentData,
) -> Result<RuntimeHandle, Box<dyn Error>> {
    Ok(Runtime::start(RuntimeSetup {
        bus: Some(BusSetup::default()),
        artifacts: Some(ArtifactFiles::new(&scratch.0)),
        environments: EnvironmentsSetup {
            state: RuntimeState {
                environments: vec![environment],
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

fn grouped_environment(root: &Path) -> Result<EnvironmentData, Box<dyn Error>> {
    let mut data = chat_environment()?;
    let group = data.add_group(root.to_path_buf(), None);
    if let Some(node) = data
        .nodes
        .iter_mut()
        .find(|node| node.id == TerminalId(CALLER))
    {
        node.group = Some(group);
    }
    Ok(data)
}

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
fn a_chat_with_only_artifacts_on_is_launched_with_the_code_tools_server() -> TestResult {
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

fn ask(runtime: &RuntimeHandle, request: Request) -> Result<Response, Box<dyn Error>> {
    let endpoint = &runtime.bus().ok_or(NO_BUS)?.endpoint;
    let caller = Caller::Terminal(TerminalHandle {
        environment: ENVIRONMENT.to_owned(),
        terminal: CALLER,
    });
    Ok(call(
        &endpoint.address.to_string(),
        &endpoint.token,
        &caller,
        request,
    )?)
}

fn report() -> Value {
    json!({
        "title": "Q1 Sales",
        "messages": [{
            "version": "1.0",
            "createSurface": {
                "surfaceId": "draft",
                "catalogId": CATALOG,
                "components": [{ "id": "root", "component": "Text", "text": "Revenue grew 12%" }]
            }
        }]
    })
}

fn create() -> Request {
    Request::Artifact {
        name: "create_artifact".to_owned(),
        arguments: report(),
    }
}

fn next_change(events: &mut EventReceiver) -> Result<ArtifactChanged, Box<dyn Error>> {
    loop {
        if let Feed::Event(event) = block_on(events.next()).ok_or(FEED_ENDED)? {
            if let EventKind::ArtifactChanged(changed) = event.kind {
                return Ok(changed);
            }
        }
    }
}

fn chat_opened(events: &mut EventReceiver) -> Result<(), Box<dyn Error>> {
    loop {
        if let Feed::Event(event) = block_on(events.next()).ok_or(FEED_ENDED)? {
            if matches!(event.kind, EventKind::ChatOpened { .. }) {
                return Ok(());
            }
        }
    }
}

#[test]
fn an_agent_s_artifact_is_kept_announced_and_read_back() -> TestResult {
    let scratch = Scratch::new("create");
    let runtime = started(&scratch, Artifacts::On)?;
    let mut events = runtime.subscribe();
    let Response::Artifact(answer) = ask(&runtime, create())? else {
        return Err("the bus did not answer as an artifact".into());
    };
    assert_eq!(answer.outcome, ArtifactToolOutcome::Done);
    let written: Value = serde_json::from_str(&answer.text)?;
    assert_eq!(written["artifact_id"], json!("art_1"));
    assert!(scratch.0.join("artifacts/art_1/v1.json").is_file());
    assert_eq!(
        next_change(&mut events)?,
        ArtifactChanged {
            artifact: ArtifactId::new("art_1".to_owned()),
            version: 1,
            title: "Q1 Sales".to_owned(),
            chat: Some(AgentRef {
                environment: EnvironmentName::new(ENVIRONMENT.to_owned()),
                terminal: TerminalId(CALLER),
            }),
        }
    );
    let read = Command::Artifact(ArtifactCommand::Read {
        artifact: ArtifactId::new("art_1".to_owned()),
        version: None,
        chat: Some(chat()),
    });
    let (reply, shown) = runtime.send_asking(runtime.next_request(), read);
    assert_eq!(block_on(reply)?, Reply::Accepted);
    assert!(matches!(
        block_on(shown)?,
        Answer::Artifact(shown) if shown.title == "Q1 Sales" && shown.versions == vec![1]
    ));
    Ok(())
}

#[test]
fn a_chat_records_the_artifact_it_wrote_on_the_turn_that_asked() -> TestResult {
    let scratch = Scratch::new("recorded");
    let runtime = started(&scratch, Artifacts::On)?;
    let mut events = runtime.subscribe();
    runtime.open_chat(chat(), asking_start());
    chat_opened(&mut events)?;
    let Response::Artifact(answer) = ask(&runtime, create())? else {
        return Err("the bus did not answer as an artifact".into());
    };
    assert_eq!(answer.outcome, ArtifactToolOutcome::Done);
    assert_eq!(
        next_change(&mut events)?.artifact,
        ArtifactId::new("art_1".to_owned())
    );
    let state = block_on(runtime.snapshot(Scope::Runtime))?;
    let environment = state
        .environments
        .iter()
        .find(|environment| environment.name.as_str() == ENVIRONMENT)
        .ok_or(NO_ENVIRONMENT)?;
    let node = environment
        .nodes
        .iter()
        .find(|node| node.id == TerminalId(CALLER))
        .ok_or(NO_NODE)?;
    let turn = ChatTurn {
        turn: TurnPrint::from(PROMPT),
        repeat: 0,
    };
    assert_eq!(
        node.written_artifacts
            .on_turn(turn)
            .map(|written| (written.artifact.as_str(), written.version))
            .collect::<Vec<_>>(),
        vec![("art_1", 1)]
    );
    Ok(())
}

#[test]
fn an_invalid_artifact_is_refused_to_the_agent_with_its_errors() -> TestResult {
    let scratch = Scratch::new("invalid");
    let runtime = started(&scratch, Artifacts::On)?;
    let broken = Request::Artifact {
        name: "create_artifact".to_owned(),
        arguments: json!({ "title": "Empty", "messages": [] }),
    };
    let Response::Artifact(answer) = ask(&runtime, broken)? else {
        return Err("the bus did not answer as an artifact".into());
    };
    assert_eq!(answer.outcome, ArtifactToolOutcome::Failed);
    assert!(answer.text.contains("\"ok\":false"));
    Ok(())
}

fn illustrated_report() -> Request {
    Request::Artifact {
        name: "create_artifact".to_owned(),
        arguments: json!({
            "title": "Illustrated",
            "messages": [{
                "version": "1.0",
                "createSurface": {
                    "surfaceId": "illustrated",
                    "catalogId": CATALOG,
                    "components": [
                        { "id": "root", "component": "Column", "children": ["good", "escape", "big"] },
                        { "id": "good", "component": "Image", "url": "logo.png" },
                        { "id": "escape", "component": "Image", "url": "../secret.png" },
                        { "id": "big", "component": "Image", "url": "big.png" }
                    ]
                }
            }]
        }),
    }
}

#[test]
fn an_artifact_read_carries_the_group_images_it_references_and_skips_escapes_and_oversize(
) -> TestResult {
    let scratch = Scratch::new("group-images");
    let root = scratch.0.clone();
    std::fs::create_dir_all(&root)?;
    let logo = b"a small png";
    std::fs::write(root.join("logo.png"), logo)?;
    std::fs::write(root.join("big.png"), vec![0_u8; 1024 * 1024 + 1])?;
    let secret = std::env::temp_dir().join(format!(
        "krad-runtime-artifact-secret-{}-{}.png",
        std::process::id(),
        "artifacts"
    ));
    std::fs::write(&secret, b"a secret")?;
    let runtime = started_in(
        &scratch,
        Settings {
            artifacts: Artifacts::On,
            ..Settings::default()
        },
        grouped_environment(&root)?,
    )?;
    let Response::Artifact(answer) = ask(&runtime, illustrated_report())? else {
        return Err("the bus did not answer as an artifact".into());
    };
    assert_eq!(answer.outcome, ArtifactToolOutcome::Done);
    let read = Command::Artifact(ArtifactCommand::Read {
        artifact: ArtifactId::new("art_1".to_owned()),
        version: None,
        chat: Some(chat()),
    });
    let (reply, shown) = runtime.send_asking(runtime.next_request(), read);
    assert_eq!(block_on(reply)?, Reply::Accepted);
    let Answer::Artifact(shown) = block_on(shown)? else {
        return Err("the read did not answer as an artifact".into());
    };
    assert_eq!(shown.images.len(), 1);
    assert_eq!(shown.images[0].path, "logo.png");
    assert_eq!(shown.images[0].bytes, logo);
    std::fs::remove_file(&secret)?;
    Ok(())
}

#[test]
fn with_artifacts_off_the_bus_refuses_and_writes_nothing() -> TestResult {
    let scratch = Scratch::new("off");
    let runtime = started(&scratch, Artifacts::Off)?;
    let Response::Error(error) = ask(&runtime, create())? else {
        return Err("artifacts answered while off".into());
    };
    assert_eq!(error.code, BusErrorCode::Unsupported);
    assert!(!scratch.0.join("artifacts").exists());
    Ok(())
}
