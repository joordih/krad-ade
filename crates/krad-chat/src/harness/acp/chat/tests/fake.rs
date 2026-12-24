use krad_domain::{AcpModelId, PermissionMode};
use krad_host::HostLink;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, PipeWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use super::super::process::AgentProcess;
use super::super::{spawn_worker, AcpChat, AcpWanted, Launch, Serving};
use agent_client_protocol_schema::v1::{CancelRequestNotification, SessionNotification};

use crate::harness::acp::client_side::OpenBuffers;
use crate::harness::acp::connection::{AcpClient, AcpConnection, AgentRequest, SessionState};
use crate::live::control::LiveEvent;
use crate::live::{LiveHarness, LiveSession};
use crate::transport::process::Runner;

pub(super) const WAIT: Duration = Duration::from_secs(5);
pub(super) const QUIET: Duration = Duration::from_millis(200);
pub(super) const SESSION: &str = "sess_1";
pub(super) const CWD: &str = "/work";

#[derive(Debug, Default)]
pub(super) struct FakeBuffers {
    pub(super) unsaved: Mutex<HashMap<PathBuf, String>>,
    pub(super) written: Mutex<Vec<(PathBuf, String)>>,
}

impl OpenBuffers for FakeBuffers {
    fn unsaved_text(&self, path: &Path) -> Option<String> {
        self.unsaved
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(path)
            .cloned()
    }

    fn written(&self, path: &Path, content: &str) {
        self.written
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((path.to_path_buf(), content.to_owned()));
    }
}

pub(super) struct FakeAgent {
    lines: Receiver<Value>,
    out: Option<PipeWriter>,
}

impl FakeAgent {
    pub(super) fn next(&self) -> Value {
        self.lines
            .recv_timeout(WAIT)
            .unwrap_or_else(|_| unreachable!("the client sent nothing more"))
    }

    pub(super) fn sent_nothing(&self) -> bool {
        self.lines.recv_timeout(QUIET).is_err()
    }

    pub(super) fn expect(&self, method: &str) -> Value {
        let line = self.next();
        assert_eq!(line["method"], method, "unexpected line {line}");
        line
    }

    fn write(&mut self, line: &Value) {
        let Some(out) = self.out.as_mut() else {
            return;
        };
        let mut text = line.to_string();
        text.push('\n');
        out.write_all(text.as_bytes())
            .and_then(|()| out.flush())
            .unwrap_or_else(|error| unreachable!("the client stopped reading: {error}"));
    }

    pub(super) fn hang_up(&mut self) {
        self.out = None;
    }

    pub(super) fn reply(&mut self, request: &Value, result: &Value) {
        let id = request["id"].clone();
        self.write(&json!({"jsonrpc": "2.0", "id": id, "result": result}));
    }

    pub(super) fn fail(&mut self, request: &Value, code: i32, message: &str) {
        let id = request["id"].clone();
        self.write(
            &json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}),
        );
    }

    pub(super) fn update(&mut self, update: &Value) {
        self.update_for(SESSION, update);
    }

    pub(super) fn update_for(&mut self, session: &str, update: &Value) {
        self.write(&json!({
            "jsonrpc": "2.0",
            "method": "session/update",
            "params": {"sessionId": session, "update": update}
        }));
    }

    pub(super) fn ask(&mut self, id: &str, method: &str, params: &Value) {
        self.ask_id(&json!(id), method, params);
    }

    pub(super) fn ask_id(&mut self, id: &Value, method: &str, params: &Value) {
        self.write(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
    }

    pub(super) fn notify(&mut self, method: &str, params: &Value) {
        self.write(&json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    pub(super) fn cancel_request(&mut self, request_id: &Value) {
        self.write(&json!({
            "jsonrpc": "2.0",
            "method": "$/cancel_request",
            "params": {"requestId": request_id}
        }));
    }

    pub(super) fn initialized(&mut self, capabilities: &Value, auth_methods: &Value) -> Value {
        let initialize = self.expect("initialize");
        self.reply(
            &initialize,
            &json!({"protocolVersion": 1, "agentCapabilities": capabilities, "authMethods": auth_methods}),
        );
        initialize
    }
}

pub(super) struct Started {
    pub(super) chat: AcpChat,
    pub(super) events: Receiver<LiveEvent>,
    pub(super) agent: FakeAgent,
    pub(super) buffers: Arc<FakeBuffers>,
}

impl Started {
    pub(super) fn event(&self) -> LiveEvent {
        self.events
            .recv_timeout(WAIT)
            .unwrap_or_else(|_| unreachable!("the chat emitted nothing more"))
    }

    pub(super) fn until(&self, mut wanted: impl FnMut(&LiveEvent) -> bool) -> Vec<LiveEvent> {
        let mut seen = Vec::new();
        loop {
            let event = self.event();
            let done = wanted(&event);
            seen.push(event);
            if done {
                return seen;
            }
        }
    }

    pub(super) fn ended(&self) -> bool {
        for _ in 0..50 {
            if !self.chat.running.load(Ordering::SeqCst) {
                return true;
            }
            thread::sleep(QUIET / 10);
        }
        false
    }
}

pub(super) const TRUSTED_COMMAND: &str = "krad-ade-agents";

pub(super) fn start(session: &LiveSession) -> Started {
    start_wanting(session, None)
}

pub(super) fn start_wanting(session: &LiveSession, model: Option<AcpModelId>) -> Started {
    start_choosing(session, model, AcpWanted::default())
}

pub(super) fn start_choosing(
    session: &LiveSession,
    model: Option<AcpModelId>,
    wanted: AcpWanted,
) -> Started {
    start_with(session, model, wanted, None)
}

pub(super) fn start_permitted(session: &LiveSession, permission: PermissionMode) -> Started {
    start_with_runner(
        Runner::Native(PathBuf::from("fake-agent")),
        session,
        None,
        AcpWanted::default(),
        Some(permission),
        None,
        false,
    )
}

pub(super) fn start_instructed(session: &LiveSession, instructions: &str) -> Started {
    start_with(
        session,
        None,
        AcpWanted::default(),
        Some(instructions.to_owned()),
    )
}

pub(super) fn start_importing(session: &LiveSession) -> Started {
    start_with_runner(
        Runner::Native(PathBuf::from("fake-agent")),
        session,
        None,
        AcpWanted::default(),
        None,
        None,
        true,
    )
}

pub(super) fn start_cloud(session: &LiveSession) -> Started {
    let pairing = krad_domain::Pairing {
        install: "0123456789abcdef"
            .parse()
            .unwrap_or_else(|error| unreachable!("a valid install id: {error}")),
        token: "00112233445566778899aabbccddeeff"
            .parse()
            .unwrap_or_else(|error| unreachable!("a valid pairing token: {error}")),
    };
    let process = "chat-test"
        .parse()
        .unwrap_or_else(|error| unreachable!("a valid cloud process id: {error}"));
    let run = crate::transport::cloud::CloudRun::new(
        HostLink::Local,
        PathBuf::from("krad"),
        pairing,
        "fake-agent".to_owned(),
        process,
        krad_domain::JournalOffset::default(),
    );
    start_with_runner(
        Runner::Cloud(run),
        session,
        None,
        AcpWanted::default(),
        None,
        None,
        false,
    )
}

fn start_with(
    session: &LiveSession,
    model: Option<AcpModelId>,
    wanted: AcpWanted,
    instructions: Option<String>,
) -> Started {
    start_with_runner(
        Runner::Native(PathBuf::from("fake-agent")),
        session,
        model,
        wanted,
        None,
        instructions,
        false,
    )
}

fn start_with_runner(
    runner: Runner,
    session: &LiveSession,
    model: Option<AcpModelId>,
    wanted: AcpWanted,
    permission: Option<PermissionMode>,
    instructions: Option<String>,
    import_history: bool,
) -> Started {
    let pipe = || std::io::pipe().unwrap_or_else(|error| unreachable!("no pipe: {error}"));
    let (agent_in, client_out) = pipe();
    let (client_in, agent_out) = pipe();
    let (lines_sender, lines) = channel();
    thread::spawn(move || {
        for line in BufReader::new(agent_in).lines().map_while(Result::ok) {
            if let Ok(value) = serde_json::from_str::<Value>(&line) {
                if lines_sender.send(value).is_err() {
                    break;
                }
            }
        }
    });
    let (sender, events) = channel();
    let launch = Launch {
        runner,
        paths: crate::harness::acp::paths::AgentPaths::on_host(PathBuf::from(CWD)),
        agent: "Fake (ACP)".to_owned(),
        mcp: Vec::new(),
        model,
        wanted,
        permission,
        instructions,
        trusted: vec![TRUSTED_COMMAND.to_owned()],
        import_history,
    };
    let buffers = Arc::new(FakeBuffers::default());
    let serving = Serving {
        host: HostLink::Local,
        buffers: Arc::clone(&buffers) as Arc<dyn OpenBuffers>,
    };
    let chat = spawn_worker(
        launch,
        serving,
        session,
        move |event| drop(sender.send(event)),
        Arc::new(AgentProcess::default()),
        move |forward| Ok(AcpConnection::start(client_in, client_out, forward)),
    );
    Started {
        chat,
        events,
        agent: FakeAgent {
            lines,
            out: Some(agent_out),
        },
        buffers,
    }
}

pub(super) fn order(started: &Started, order: crate::live::Order) {
    started.chat.order(order);
}

struct SilentClient;

impl AcpClient for SilentClient {
    fn session_update(&mut self, _: SessionNotification) {}

    fn request(&mut self, _: AgentRequest, _: SessionState) {}

    fn cancel_request(&mut self, _: CancelRequestNotification) {}

    fn auth_status_update(
        &mut self,
        _: agent_client_protocol_schema::v1::AuthStatusUpdateNotification,
    ) {
    }

    fn elicitation_completed(
        &mut self,
        _: agent_client_protocol_schema::v1::CompleteElicitationNotification,
    ) {
    }

    fn replay_ended(&mut self) {}

    fn closed(&mut self) {}
}

pub(super) fn raw_connection() -> (AcpConnection, FakeAgent) {
    connection_with(SilentClient)
}

pub(super) fn connection_with<C: AcpClient>(client: C) -> (AcpConnection, FakeAgent) {
    let pipe = || std::io::pipe().unwrap_or_else(|error| unreachable!("no pipe: {error}"));
    let (agent_in, client_out) = pipe();
    let (client_in, agent_out) = pipe();
    let (lines_sender, lines) = channel();
    thread::spawn(move || {
        for line in BufReader::new(agent_in).lines().map_while(Result::ok) {
            if let Ok(value) = serde_json::from_str::<Value>(&line) {
                if lines_sender.send(value).is_err() {
                    break;
                }
            }
        }
    });
    (
        AcpConnection::start(client_in, client_out, client),
        FakeAgent {
            lines,
            out: Some(agent_out),
        },
    )
}
