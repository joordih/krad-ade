#[path = "artifacts/acp_launch.rs"]
#[cfg(unix)]
mod acp_launch;

use futures::executor::block_on;
use futures::StreamExt as _;
use krad_agents::{call, Caller, ErrorCode as BusErrorCode, Request, Response, TerminalHandle};
use krad_chat::{new_session_id, LiveSession};
use krad_domain::agents_api::ArtifactToolOutcome;
use krad_domain::{
    AgentPreset, Artifacts, ChatMessage, ChatTurn, EnvironmentData, EnvironmentName, RuntimeState,
    Settings, Speaker, TerminalId, TerminalNode, TurnPrint,
};
use krad_protocol::{
    AgentRef, Answer, ArtifactChanged, ArtifactCommand, ArtifactId, Command, EventKind, Feed,
    Reply, Scope,
};
use krad_runtime::{
    BusSetup, ChatBrief, ChatStart, EnvironmentsSetup, EventReceiver, Runtime, RuntimeHandle,
    RuntimeSetup, SettingsSetup,
};
use krad_store::ArtifactFiles;
use serde_json::{json, Value};
use std::error::Error;
use std::path::{Path, PathBuf};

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
