#[path = "support/feed.rs"]
mod feed;

use feed::TestFeed;
use futures::executor::block_on;
use krad_agents::{call, Caller, Request, Response, TerminalHandle};
use krad_chat::new_session_id;
use krad_domain::{
    ArtifactChange, ArtifactFileMap, ArtifactFiles, ArtifactId, ArtifactInfo, ArtifactVersion,
    EnvironmentData, EnvironmentName, NodeEdit, NodeKind, RuntimeState, TerminalId, TerminalNode,
    MAX_ARTIFACT_BYTES,
};
use krad_protocol::{
    AgentRef, Answer, ArtifactCommand, Command, EventKind, NodeCommand, Reply, Unreadable,
};
use krad_runtime::{BusSetup, EnvironmentsSetup, Runtime, RuntimeHandle, RuntimeSetup};
use krad_store::Artifacts;
use std::error::Error;
use std::path::PathBuf;
use std::time::Duration;

type TestResult = Result<(), Box<dyn Error>>;

const ENVIRONMENT: &str = "main";
const WAIT: Duration = Duration::from_secs(10);
const CHAT: u64 = 4;
const OTHER_CHAT: u64 = 5;
const TERMINAL: u64 = 6;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!(
            "krad-runtime-artifacts-{}",
            new_session_id().as_str()
        )))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

fn node(id: u64, kind: NodeKind) -> Result<TerminalNode, serde_json::Error> {
    let mut node: TerminalNode =
        serde_json::from_value(serde_json::json!({"id": id, "title": "Agent", "state": "Idle"}))?;
    node.kind = kind;
    Ok(node)
}

fn start(folder: &Folder) -> Result<(RuntimeHandle, TestFeed), Box<dyn Error>> {
    let mut data = EnvironmentData::empty(EnvironmentName::new(ENVIRONMENT.to_owned()));
    data.nodes = vec![
        node(CHAT, NodeKind::Chat)?,
        node(OTHER_CHAT, NodeKind::Chat)?,
        node(TERMINAL, NodeKind::Terminal)?,
    ];
    let runtime = Runtime::start(RuntimeSetup {
        bus: Some(BusSetup::default()),
        artifacts: Some(Artifacts::new(folder.0.clone())),
        environments: EnvironmentsSetup {
            state: RuntimeState {
                environments: vec![data],
                ..RuntimeState::default()
            },
            file: None,
        },
        ..RuntimeSetup::default()
    })?;
    let (feed, _) = TestFeed::follow(&runtime)?;
    Ok((runtime, feed))
}

fn ask(
    runtime: &RuntimeHandle,
    terminal: u64,
    request: Request,
) -> Result<Response, Box<dyn Error>> {
    let endpoint = &runtime.bus().ok_or("no bus")?.endpoint;
    let caller = Caller::Terminal(TerminalHandle {
        environment: ENVIRONMENT.to_owned(),
        terminal,
    });
    Ok(call(
        &endpoint.address.to_string(),
        &endpoint.token,
        &caller,
        request,
    )?)
}

fn page(text: &str) -> Result<ArtifactFileMap, Box<dyn Error>> {
    Ok(ArtifactFileMap::from([(
        "index.html".parse()?,
        text.to_owned(),
    )]))
}

fn create(text: &str) -> Result<Request, Box<dyn Error>> {
    Ok(Request::CreateArtifact {
        title: "Sales".parse()?,
        files: ArtifactFiles::try_from(page(text)?)?,
    })
}

fn announced(feed: &TestFeed) -> Result<(AgentRef, ArtifactInfo), Box<dyn Error>> {
    feed.until(WAIT, None, |kind| match kind {
        EventKind::ArtifactSaved { chat, artifact } => Some((chat, artifact)),
        _ => None,
    })?
    .ok_or_else(|| "no artifact was announced".into())
}

fn answered(runtime: &RuntimeHandle, command: ArtifactCommand) -> Result<Answer, Box<dyn Error>> {
    let (reply, answer) = runtime.send_asking(runtime.next_request(), Command::Artifact(command));
    assert_eq!(block_on(reply)?, Reply::Accepted);
    Ok(block_on(answer)?)
}

fn chat(terminal: u64) -> AgentRef {
    AgentRef {
        environment: EnvironmentName::new(ENVIRONMENT.to_owned()),
        terminal: TerminalId(terminal),
    }
}

#[test]
fn a_chat_s_artifact_is_kept_announced_and_read_by_version() -> TestResult {
    let folder = Folder::new();
    let (runtime, feed) = start(&folder)?;
    let large = "\0".repeat(MAX_ARTIFACT_BYTES);
    let created = ask(&runtime, CHAT, create(&large)?)?;
    assert!(matches!(created, Response::ArtifactSaved(_)), "{created:?}");
    assert_eq!(announced(&feed)?.0, chat(CHAT));
    let updated = ask(
        &runtime,
        CHAT,
        Request::UpdateArtifact(ArtifactChange {
            artifact: ArtifactId::FIRST,
            title: Some("Sales by month".parse()?),
            files: page("two")?,
            remove: Vec::new(),
        }),
    )?;
    let Response::ArtifactSaved(info) = updated else {
        return Err(format!("{updated:?}").into());
    };
    assert_eq!(announced(&feed)?.1, info);
    assert_eq!(info.latest, ArtifactVersion(2));
    assert_eq!(
        answered(&runtime, ArtifactCommand::List { chat: chat(CHAT) })?,
        Answer::Artifacts {
            artifacts: vec![info]
        }
    );
    let first = answered(
        &runtime,
        ArtifactCommand::Read {
            chat: chat(CHAT),
            artifact: ArtifactId::FIRST,
            version: Some(ArtifactVersion::FIRST),
        },
    )?;
    let Answer::Artifact { content } = first else {
        return Err("no content".into());
    };
    assert_eq!(content.files.get(&"index.html".parse()?), Some(&*large));
    Ok(())
}

#[test]
fn an_artifact_is_out_of_reach_of_other_chats_and_terminals() -> TestResult {
    let folder = Folder::new();
    let (runtime, _feed) = start(&folder)?;
    ask(&runtime, CHAT, create("mine")?)?;
    let read = Request::ReadArtifact {
        artifact: ArtifactId::FIRST,
        version: None,
    };
    assert!(matches!(
        ask(&runtime, CHAT, read.clone())?,
        Response::Artifact(_)
    ));
    let other = ask(&runtime, OTHER_CHAT, read)?;
    assert!(
        matches!(&other, Response::Error(error) if error.code == krad_agents::ErrorCode::NotFound),
        "{other:?}"
    );
    let terminal = ask(&runtime, TERMINAL, create("no")?)?;
    assert!(
        matches!(&terminal, Response::Error(error) if error.code == krad_agents::ErrorCode::Forbidden),
        "{terminal:?}"
    );
    assert_eq!(
        answered(
            &runtime,
            ArtifactCommand::Read {
                chat: chat(OTHER_CHAT),
                artifact: ArtifactId::FIRST,
                version: None,
            }
        )?,
        Answer::Unreadable {
            unreadable: Unreadable::Missing
        }
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_save_that_outlives_its_chat_leaves_nothing_behind() -> TestResult {
    use std::io::Write as _;
    let folder = Folder::new();
    let (runtime, _feed) = start(&folder)?;
    ask(&runtime, CHAT, create("one")?)?;
    let kept = std::fs::read_dir(folder.0.join("artifacts"))?
        .next()
        .ok_or("no artifacts folder")??
        .path()
        .join(CHAT.to_string());
    let first = kept.join("1").join("1.json");
    let stored = std::fs::read(&first)?;
    std::fs::remove_file(&first)?;
    assert!(std::process::Command::new("mkfifo")
        .arg(&first)
        .status()?
        .success());
    let change = Request::UpdateArtifact(ArtifactChange {
        artifact: ArtifactId::FIRST,
        title: None,
        files: page("two")?,
        remove: Vec::new(),
    });
    let answered = std::thread::scope(|scope| -> Result<Response, Box<dyn Error>> {
        let saving = scope.spawn(|| ask(&runtime, CHAT, change).map_err(|error| error.to_string()));
        let mut reading = std::fs::OpenOptions::new().write(true).open(&first)?;
        let close = Command::Node(NodeCommand {
            environment: EnvironmentName::new(ENVIRONMENT.to_owned()),
            edit: NodeEdit::Close {
                terminal: TerminalId(CHAT),
            },
        });
        assert_eq!(
            block_on(runtime.send(runtime.next_request(), close))?,
            Reply::Accepted
        );
        reading.write_all(&stored)?;
        drop(reading);
        Ok(saving.join().map_err(|_| "the save panicked")??)
    })?;
    assert!(
        matches!(&answered, Response::Error(error) if error.code == krad_agents::ErrorCode::NotFound),
        "{answered:?}"
    );
    let limit = std::time::Instant::now() + WAIT;
    while kept.exists() && std::time::Instant::now() < limit {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!kept.exists());
    Ok(())
}
