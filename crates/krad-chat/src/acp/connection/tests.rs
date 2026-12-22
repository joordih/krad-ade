use super::*;
use crate::acp::rpc::ErrorCode;
use crate::acp::{
    ClientCapabilities, CloseSessionRequest, ContentBlock, CreateElicitationResponse,
    ElicitationContentValue, ElicitationProperty, ElicitationScope, FileSystemCapabilities,
    Implementation, McpServer, PermissionOptionKind, ProtocolVersion, ReadTextFileResponse,
    RequestId, RequestPermissionOutcome, RequestPermissionResponse, SessionId, SessionUpdate,
    StopReason, TextContent, ToolCallContent, ToolCallStatus, ToolKind,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::error::Error;
use std::io::{pipe, BufRead, BufReader, PipeReader, PipeWriter, Write};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

type TestResult = Result<(), Box<dyn Error>>;

const WAIT: Duration = Duration::from_secs(5);
const QUIET: Duration = Duration::from_millis(200);

#[derive(Debug)]
enum Seen {
    Update(SessionNotification),
    Request(AgentRequest),
    CancelRequest(CancelRequestNotification),
    ReplayEnded,
    Closed,
}

struct FakeClient {
    seen: Sender<Seen>,
}

impl AcpClient for FakeClient {
    fn session_update(&mut self, notification: SessionNotification) {
        self.seen
            .send(Seen::Update(notification))
            .unwrap_or_default();
    }

    fn request(&mut self, request: AgentRequest, _session: SessionState) {
        match request {
            AgentRequest::ReadTextFile(read, responder) => {
                responder.reply(&ReadTextFileResponse {
                    content: format!("contents of {}", read.path.display()),
                });
            }
            AgentRequest::RequestPermission(ask, responder) => {
                let Some(allow) = ask
                    .options
                    .into_iter()
                    .find(|option| option.kind == PermissionOptionKind::AllowOnce)
                else {
                    return;
                };
                responder.reply(&RequestPermissionResponse {
                    outcome: RequestPermissionOutcome::Selected {
                        option_id: allow.option_id,
                    },
                });
            }
            other => self.seen.send(Seen::Request(other)).unwrap_or_default(),
        }
    }

    fn cancel_request(&mut self, notification: CancelRequestNotification) {
        self.seen
            .send(Seen::CancelRequest(notification))
            .unwrap_or_default();
    }

    fn replay_ended(&mut self) {
        self.seen.send(Seen::ReplayEnded).unwrap_or_default();
    }

    fn closed(&mut self) {
        self.seen.send(Seen::Closed).unwrap_or_default();
    }
}

struct FakeAgent {
    reads: BufReader<PipeReader>,
    writes: PipeWriter,
}

impl FakeAgent {
    fn receive(&mut self) -> Result<Value, Box<dyn Error>> {
        let mut line = String::new();
        self.reads.read_line(&mut line)?;
        Ok(serde_json::from_str(&line)?)
    }

    fn send(&mut self, line: &str) -> TestResult {
        writeln!(self.writes, "{line}")?;
        Ok(())
    }
}

fn connect() -> Result<(AcpConnection, FakeAgent, Receiver<Seen>), Box<dyn Error>> {
    let (client_reads, agent_writes) = pipe()?;
    let (agent_reads, client_writes) = pipe()?;
    let (seen, events) = channel();
    let connection = AcpConnection::start(client_reads, client_writes, FakeClient { seen });
    let agent = FakeAgent {
        reads: BufReader::new(agent_reads),
        writes: agent_writes,
    };
    Ok((connection, agent, events))
}

fn next_update(events: &Receiver<Seen>) -> Result<SessionUpdate, Box<dyn Error>> {
    match events.recv_timeout(WAIT)? {
        Seen::Update(notification) => Ok(notification.update),
        other => unreachable!("expected an update, got {other:?}"),
    }
}

fn session() -> SessionId {
    SessionId("sess_abc123def456".to_owned())
}

#[test]
fn the_initialize_handshake_offers_the_clients_capabilities_and_reads_the_agents() -> TestResult {
    let (connection, mut agent, _events) = connect()?;
    let pending = connection.initialize(&InitializeRequest {
        protocol_version: ProtocolVersion::V1,
        client_capabilities: ClientCapabilities {
            fs: FileSystemCapabilities {
                read_text_file: true,
                write_text_file: true,
            },
            terminal: true,
            ..ClientCapabilities::default()
        },
        client_info: Some(Implementation {
            name: "krad_ade".to_owned(),
            title: Some("Krad ADE".to_owned()),
            version: "1.0.0".to_owned(),
        }),
    });
    assert_eq!(
        agent.receive()?,
        json!({
            "jsonrpc": "2.0",
            "id": 0,
            "method": "initialize",
            "params": {
                "protocolVersion": 1,
                "clientCapabilities": {
                    "fs": {"readTextFile": true, "writeTextFile": true},
                    "terminal": true,
                    "auth": {"terminal": false}
                },
                "clientInfo": {"name": "krad_ade", "title": "Krad ADE", "version": "1.0.0"}
            }
        })
    );
    agent.send(
        r#"{"jsonrpc":"2.0","id":0,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":true,"promptCapabilities":{"image":true,"audio":true,"embeddedContext":true},"mcpCapabilities":{"http":true,"sse":true},"sessionCapabilities":{}},"agentInfo":{"name":"my-agent","title":"My Agent","version":"1.0.0"},"authMethods":[]}}"#,
    )?;
    let response = pending.wait_timeout(WAIT)?;
    assert_eq!(response.protocol_version, ProtocolVersion::V1);
    assert!(response.agent_capabilities.load_session);
    assert!(
        response
            .agent_capabilities
            .prompt_capabilities
            .embedded_context
    );
    assert!(response.agent_capabilities.mcp_capabilities.sse);
    assert_eq!(
        response.agent_info.map(|info| info.name),
        Some("my-agent".to_owned())
    );
    Ok(())
}

#[test]
fn a_prompt_streams_thoughts_text_tool_calls_and_a_plan_before_its_stop_reason() -> TestResult {
    let (connection, mut agent, events) = connect()?;
    let pending = connection.prompt(&PromptRequest {
        session_id: session(),
        prompt: vec![ContentBlock::Text(TextContent {
            text: "Can you analyze this code for potential issues?".to_owned(),
        })],
    });
    let sent = agent.receive()?;
    assert_eq!(sent["method"], "session/prompt");
    assert_eq!(sent["params"]["sessionId"], "sess_abc123def456");
    assert_eq!(sent["params"]["prompt"][0]["type"], "text");
    for line in [
        r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"sess_abc123def456","update":{"sessionUpdate":"agent_thought_chunk","content":{"type":"text","text":"Looking at the code first."}}}}"#,
        r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"sess_abc123def456","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"I'll analyze your code for potential issues."}}}}"#,
        r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"sess_abc123def456","update":{"sessionUpdate":"tool_call","toolCallId":"call_001","title":"Analyzing Python code","kind":"other","status":"pending"}}}"#,
        r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"sess_abc123def456","update":{"sessionUpdate":"tool_call_update","toolCallId":"call_001","status":"completed","content":[{"type":"content","content":{"type":"text","text":"Analysis complete: no issues found."}}]}}}"#,
        r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"sess_abc123def456","update":{"sessionUpdate":"plan","entries":[{"content":"Check for syntax errors","priority":"high","status":"pending"},{"content":"Identify potential type issues","priority":"medium","status":"pending"}]}}}"#,
    ] {
        agent.send(line)?;
    }
    agent.send(r#"{"jsonrpc":"2.0","id":0,"result":{"stopReason":"end_turn"}}"#)?;
    assert!(matches!(
        next_update(&events)?,
        SessionUpdate::AgentThoughtChunk(chunk)
            if chunk.content == ContentBlock::Text(TextContent { text: "Looking at the code first.".to_owned() })
    ));
    assert!(matches!(
        next_update(&events)?,
        SessionUpdate::AgentMessageChunk(_)
    ));
    assert!(matches!(
        next_update(&events)?,
        SessionUpdate::ToolCall(call)
            if call.kind == ToolKind::Other && call.status == ToolCallStatus::Pending
    ));
    assert!(matches!(
        next_update(&events)?,
        SessionUpdate::ToolCallUpdate(update)
            if update.status == Some(ToolCallStatus::Completed)
                && matches!(update.content.as_deref(), Some([ToolCallContent::Content { .. }]))
    ));
    assert!(matches!(
        next_update(&events)?,
        SessionUpdate::Plan(plan) if plan.entries.len() == 2
    ));
    assert_eq!(pending.wait_timeout(WAIT)?.stop_reason, StopReason::EndTurn);
    Ok(())
}

#[test]
fn a_permission_request_is_answered_with_the_option_the_client_picked() -> TestResult {
    let (_connection, mut agent, _events) = connect()?;
    agent.send(
        r#"{"jsonrpc":"2.0","id":5,"method":"session/request_permission","params":{"sessionId":"sess_abc123def456","toolCall":{"toolCallId":"call_001"},"options":[{"optionId":"allow-once","name":"Allow once","kind":"allow_once"},{"optionId":"reject-once","name":"Reject","kind":"reject_once"}]}}"#,
    )?;
    assert_eq!(
        agent.receive()?,
        json!({
            "jsonrpc": "2.0",
            "id": 5,
            "result": {"outcome": {"outcome": "selected", "optionId": "allow-once"}}
        })
    );
    Ok(())
}

#[test]
fn a_file_read_from_the_agent_is_answered_by_the_client() -> TestResult {
    let (_connection, mut agent, _events) = connect()?;
    agent.send(
        r#"{"jsonrpc":"2.0","id":"read-1","method":"fs/read_text_file","params":{"sessionId":"sess_abc123def456","path":"/home/user/project/src/main.py","line":10,"limit":50}}"#,
    )?;
    assert_eq!(
        agent.receive()?,
        json!({
            "jsonrpc": "2.0",
            "id": "read-1",
            "result": {"content": "contents of /home/user/project/src/main.py"}
        })
    );
    Ok(())
}

#[test]
fn an_error_answer_reaches_the_caller_with_its_code() -> TestResult {
    let (connection, mut agent, _events) = connect()?;
    let pending = connection.new_session(&NewSessionRequest {
        cwd: PathBuf::from("/home/user/project"),
        mcp_servers: Vec::<McpServer>::new(),
        config_options: Vec::new(),
        meta: None,
    });
    let sent = agent.receive()?;
    assert_eq!(
        sent["params"],
        json!({"cwd": "/home/user/project", "mcpServers": []})
    );
    agent.send(
        r#"{"jsonrpc":"2.0","id":0,"error":{"code":-32000,"message":"Authentication required"}}"#,
    )?;
    let error = pending.wait_timeout(WAIT);
    assert!(matches!(
        error,
        Err(AcpError::Refused(RpcError { code: ErrorCode::AUTH_REQUIRED, ref message, .. }))
            if message == "Authentication required"
    ));
    Ok(())
}

#[test]
fn unknown_updates_and_stray_lines_are_skipped_without_breaking_the_stream() -> TestResult {
    let (_connection, mut agent, events) = connect()?;
    for line in [
        r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"sess_abc123def456","update":{"sessionUpdate":"hologram_update","depth":3}}}"#,
        "this is not json",
        r#"{"jsonrpc":"2.0","method":"_vendor/hint","params":{}}"#,
        r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"sess_abc123def456","update":{"sessionUpdate":"agent_message_chunk","messageId":"m1","content":{"type":"text","text":"Still here","annotations":{"priority":1}}},"_meta":{"x":1}}}"#,
    ] {
        agent.send(line)?;
    }
    assert!(matches!(
        next_update(&events)?,
        SessionUpdate::AgentMessageChunk(chunk)
            if chunk.content == ContentBlock::Text(TextContent { text: "Still here".to_owned() })
    ));
    assert!(events.recv_timeout(QUIET).is_err());
    Ok(())
}

#[test]
fn requests_the_client_cannot_or_does_not_answer_still_get_an_error() -> TestResult {
    let (_connection, mut agent, events) = connect()?;
    agent.send(r#"{"jsonrpc":"2.0","id":1,"method":"future/teleport","params":{}}"#)?;
    assert_eq!(agent.receive()?["error"]["code"], -32601);
    agent.send(r#"{"jsonrpc":"2.0","id":2,"method":"fs/read_text_file","params":{"path":3}}"#)?;
    assert_eq!(agent.receive()?["error"]["code"], -32602);
    agent.send(
        r#"{"jsonrpc":"2.0","id":3,"method":"terminal/create","params":{"sessionId":"sess_abc123def456","command":"npm","args":["test"]}}"#,
    )?;
    let Seen::Request(AgentRequest::CreateTerminal(create, responder)) =
        events.recv_timeout(WAIT)?
    else {
        unreachable!("expected a terminal to create");
    };
    assert_eq!(create.args, ["test"]);
    drop(responder);
    let answer = agent.receive()?;
    assert_eq!(answer["id"], 3);
    assert_eq!(answer["error"]["code"], -32603);
    Ok(())
}

#[test]
fn an_elicitation_request_is_read_and_answered_and_a_url_mode_is_invalid_params() -> TestResult {
    let (_connection, mut agent, events) = connect()?;
    agent.send(
        r#"{"jsonrpc":"2.0","id":"el-1","method":"elicitation/create","params":{"message":"Pick a size","mode":"form","sessionId":"sess_abc123def456","toolCallId":"call_1","requestedSchema":{"type":"object","properties":{"size":{"type":"string","enum":["s","m"]},"future":{"type":"teleport"}},"required":["size"]}}}"#,
    )?;
    let Seen::Request(AgentRequest::Elicitation(request, responder)) = events.recv_timeout(WAIT)?
    else {
        unreachable!("expected the elicitation to reach the client");
    };
    assert_eq!(request.message, "Pick a size");
    assert!(matches!(
        request.scope,
        ElicitationScope::Session(scope)
            if scope.session_id == session() && scope.tool_call_id.as_ref().map(|id| id.0.as_str()) == Some("call_1")
    ));
    assert!(request
        .requested_schema
        .properties
        .0
        .iter()
        .any(|(name, property)| {
            name == "size" && matches!(property, ElicitationProperty::String(_))
        }));
    assert!(request
        .requested_schema
        .properties
        .0
        .iter()
        .any(|(name, property)| {
            name == "future" && matches!(property, ElicitationProperty::Unknown)
        }));
    let mut content = BTreeMap::new();
    content.insert(
        "size".to_owned(),
        ElicitationContentValue::String("m".to_owned()),
    );
    responder.reply(&CreateElicitationResponse::Accept { content });
    assert_eq!(
        agent.receive()?,
        json!({
            "jsonrpc": "2.0",
            "id": "el-1",
            "result": {"action": "accept", "content": {"size": "m"}}
        })
    );

    agent.send(
        r#"{"jsonrpc":"2.0","id":"el-2","method":"elicitation/create","params":{"message":"Go here","mode":"url","url":"https://example.com","sessionId":"sess_abc123def456"}}"#,
    )?;
    assert_eq!(agent.receive()?["error"]["code"], -32602);
    agent.send(
        r#"{"jsonrpc":"2.0","id":"el-3","method":"elicitation/create","params":{"message":"Go here","mode":"teleport","sessionId":"sess_abc123def456"}}"#,
    )?;
    assert_eq!(agent.receive()?["error"]["code"], -32602);
    agent.send(
        r#"{"jsonrpc":"2.0","id":"read-2","method":"fs/read_text_file","params":{"sessionId":"sess_abc123def456","path":"/home/user/project/src/main.py"}}"#,
    )?;
    assert_eq!(
        agent.receive()?,
        json!({
            "jsonrpc": "2.0",
            "id": "read-2",
            "result": {"content": "contents of /home/user/project/src/main.py"}
        })
    );
    Ok(())
}

#[test]
fn closing_a_session_sends_session_close_and_waits_for_its_answer() -> TestResult {
    let (connection, mut agent, _events) = connect()?;
    let pending = connection.close_session(&CloseSessionRequest {
        session_id: session(),
    });
    let sent = agent.receive()?;
    assert_eq!(sent["method"], "session/close");
    assert_eq!(sent["params"], json!({"sessionId": "sess_abc123def456"}));
    agent.send(r#"{"jsonrpc":"2.0","id":0,"result":{}}"#)?;
    assert!(pending.wait_timeout(WAIT).is_ok());
    Ok(())
}

#[test]
fn a_cancel_is_a_notification_without_an_id() -> TestResult {
    let (connection, mut agent, _events) = connect()?;
    connection.cancel(&CancelNotification {
        session_id: session(),
    });
    assert_eq!(
        agent.receive()?,
        json!({
            "jsonrpc": "2.0",
            "method": "session/cancel",
            "params": {"sessionId": "sess_abc123def456"}
        })
    );
    Ok(())
}

#[test]
fn when_the_agent_exits_waiting_calls_end_and_the_client_hears_it() -> TestResult {
    let (connection, mut agent, events) = connect()?;
    let pending = connection.prompt(&PromptRequest {
        session_id: session(),
        prompt: Vec::new(),
    });
    agent.receive()?;
    drop(agent);
    assert!(matches!(pending.wait_timeout(WAIT), Err(AcpError::Gone)));
    assert!(matches!(events.recv_timeout(WAIT), Ok(Seen::Closed)));
    let late = connection.set_mode(&SetSessionModeRequest {
        session_id: session(),
        mode_id: crate::acp::ModeId("code".to_owned()),
    });
    assert!(matches!(late.wait_timeout(WAIT), Err(AcpError::Gone)));
    Ok(())
}

#[test]
fn a_replayed_journal_answers_pending_requests_but_shows_no_old_updates() -> TestResult {
    let replayed = [
        r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"sess_abc123def456","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"old"}}}}"#,
        r#"{"jsonrpc":"2.0","id":5,"method":"session/request_permission","params":{"sessionId":"sess_abc123def456","toolCall":{"toolCallId":"call_001"},"options":[{"optionId":"allow-once","name":"Allow once","kind":"allow_once"}]}}"#,
        r#"{"jsonrpc":"2.0","id":0,"result":{"stopReason":"end_turn"}}"#,
    ]
    .map(|line| format!("{line}\n"))
    .concat();
    let live = r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"sess_abc123def456","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"new"}}}}"#;
    let journal = format!("krad-journal 0 {}\n{replayed}{live}\n", replayed.len());
    let cursor = Arc::new(crate::cloud::CloudCursor::starting_at(
        krad_domain::JournalOffset(0),
    ));
    let (agent_reads, client_writes) = pipe()?;
    let (seen, events) = channel();
    let _connection = AcpConnection::start_lines(
        HarnessLines::cloud(std::io::Cursor::new(journal.into_bytes()), cursor),
        client_writes,
        FakeClient { seen },
    );
    let mut agent = BufReader::new(agent_reads);
    let mut reply = String::new();
    agent.read_line(&mut reply)?;
    assert_eq!(
        serde_json::from_str::<Value>(&reply)?,
        json!({
            "jsonrpc": "2.0",
            "id": 5,
            "result": {"outcome": {"outcome": "selected", "optionId": "allow-once"}}
        })
    );
    assert!(matches!(
        next_update(&events)?,
        SessionUpdate::AgentMessageChunk(chunk)
            if chunk.content == ContentBlock::Text(TextContent { text: "new".to_owned() })
    ));
    assert!(matches!(events.recv_timeout(WAIT)?, Seen::Closed));
    Ok(())
}

#[test]
fn an_elicitation_request_keeps_the_agents_property_order() -> TestResult {
    let (_connection, mut agent, events) = connect()?;
    agent.send(
        r#"{"jsonrpc":"2.0","id":"order","method":"elicitation/create","params":{"message":"Pick","mode":"form","sessionId":"sess_abc123def456","requestedSchema":{"type":"object","properties":{"zebra":{"type":"string"},"alpha":{"type":"string"},"middle":{"type":"string"},"first":{"type":"string"}}}}}"#,
    )?;
    let Seen::Request(AgentRequest::Elicitation(request, responder)) = events.recv_timeout(WAIT)?
    else {
        unreachable!("expected the elicitation to reach the client");
    };
    let names: Vec<&str> = request
        .requested_schema
        .properties
        .0
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["zebra", "alpha", "middle", "first"]);
    responder.reply(&CreateElicitationResponse::Cancel);
    assert_eq!(agent.receive()?["result"], json!({"action": "cancel"}));
    Ok(())
}

struct SlowWriter {
    started: Instant,
    delay: Duration,
    written: Arc<Mutex<Vec<u8>>>,
}

impl Write for SlowWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let left = self.delay.saturating_sub(self.started.elapsed());
        if !left.is_zero() {
            thread::sleep(left);
        }
        self.written
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_flush_waits_for_queued_lines_and_is_bounded() -> TestResult {
    let written = Arc::new(Mutex::new(Vec::new()));
    let (seen, _events) = channel();
    let connection = AcpConnection::start(
        std::io::empty(),
        SlowWriter {
            started: Instant::now(),
            delay: Duration::from_millis(150),
            written: Arc::clone(&written),
        },
        FakeClient { seen },
    );
    connection.cancel(&CancelNotification {
        session_id: session(),
    });
    assert!(!connection.flush(Duration::from_millis(20)));
    assert!(connection.flush(WAIT));
    let bytes = written
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let text = String::from_utf8(bytes)?;
    assert!(text.contains(r#""method":"session/cancel""#), "{text}");
    Ok(())
}

struct BlockedWriter {
    entered: Sender<()>,
    release: Receiver<()>,
    written: Arc<Mutex<Vec<u8>>>,
}

impl Write for BlockedWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let _ = self.entered.send(());
        let _ = self.release.recv();
        self.written
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_flush_bounds_its_wait_for_the_outbox_as_well_as_the_answer() -> TestResult {
    let (entered, entered_rx) = channel();
    let (release, release_rx) = channel();
    let written = Arc::new(Mutex::new(Vec::new()));
    let (seen, _events) = channel();
    let connection = AcpConnection::start(
        std::io::empty(),
        BlockedWriter {
            entered,
            release: release_rx,
            written,
        },
        FakeClient { seen },
    );
    connection.cancel(&CancelNotification {
        session_id: session(),
    });
    entered_rx.recv_timeout(WAIT)?;
    for _ in 0..super::OUTBOX_CAPACITY {
        connection.cancel(&CancelNotification {
            session_id: session(),
        });
    }
    let flushing = thread::spawn(move || {
        let began = Instant::now();
        let result = connection.flush(Duration::from_millis(80));
        (result, began.elapsed())
    });
    thread::sleep(Duration::from_millis(300));
    drop(release);
    let (result, elapsed) = flushing
        .join()
        .map_err(|_| "the flushing thread panicked")?;
    assert!(!result);
    assert!(elapsed < Duration::from_millis(250), "{elapsed:?}");
    Ok(())
}

#[test]
fn a_cancel_request_notification_reaches_the_client_with_its_request_id() -> TestResult {
    let (_connection, mut agent, events) = connect()?;
    agent
        .send(r#"{"jsonrpc":"2.0","method":"$/cancel_request","params":{"requestId":"perm-1"}}"#)?;
    match events.recv_timeout(WAIT)? {
        Seen::CancelRequest(notification) => {
            assert_eq!(
                notification.request_id,
                RequestId::Text("perm-1".to_owned())
            );
        }
        other => unreachable!("expected a cancel request, got {other:?}"),
    }
    agent.send(r#"{"jsonrpc":"2.0","method":"$/cancel_request","params":{"requestId":4}}"#)?;
    match events.recv_timeout(WAIT)? {
        Seen::CancelRequest(notification) => {
            assert_eq!(notification.request_id, RequestId::Number(4));
        }
        other => unreachable!("expected a cancel request, got {other:?}"),
    }
    Ok(())
}

#[test]
fn a_timed_out_request_sends_a_cancel_request_notification() -> TestResult {
    let (connection, mut agent, _events) = connect()?;
    let pending = connection.new_session(&NewSessionRequest {
        cwd: PathBuf::from("/home/user/project"),
        mcp_servers: Vec::<McpServer>::new(),
        config_options: Vec::new(),
        meta: None,
    });
    let sent = agent.receive()?;
    assert_eq!(sent["id"], 0);
    assert!(matches!(
        pending.wait_timeout(Duration::from_millis(20)),
        Err(AcpError::Timeout)
    ));
    assert_eq!(
        agent.receive()?,
        json!({
            "jsonrpc": "2.0",
            "method": "$/cancel_request",
            "params": {"requestId": 0}
        })
    );
    Ok(())
}

#[test]
fn a_cancelled_answer_is_reported_as_cancelled_not_refused() -> TestResult {
    let (connection, mut agent, _events) = connect()?;
    let pending = connection.prompt(&PromptRequest {
        session_id: session(),
        prompt: Vec::new(),
    });
    let sent = agent.receive()?;
    agent.send(&format!(
        r#"{{"jsonrpc":"2.0","id":{},"error":{{"code":-32800,"message":"Request cancelled"}}}}"#,
        sent["id"]
    ))?;
    assert!(matches!(
        pending.wait_timeout(WAIT),
        Err(AcpError::Cancelled)
    ));
    Ok(())
}

#[test]
fn a_successful_load_ends_the_replay_between_the_updates_it_reads() -> TestResult {
    let (connection, mut agent, events) = connect()?;
    let pending = connection.load_session(&LoadSessionRequest {
        session_id: session(),
        cwd: PathBuf::from("/home/user/project"),
        mcp_servers: Vec::<McpServer>::new(),
        config_options: Vec::new(),
    });
    let load = agent.receive()?;
    assert_eq!(load["method"], "session/load");
    agent.send(
        r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"sess_abc123def456","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"old"}}}}"#,
    )?;
    agent.send(&format!(
        r#"{{"jsonrpc":"2.0","id":{},"result":{{}}}}"#,
        load["id"]
    ))?;
    agent.send(
        r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"sess_abc123def456","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"new"}}}}"#,
    )?;
    assert!(pending.wait_timeout(WAIT).is_ok());
    assert!(matches!(events.recv_timeout(WAIT)?, Seen::Update(_)));
    assert!(matches!(events.recv_timeout(WAIT)?, Seen::ReplayEnded));
    assert!(matches!(events.recv_timeout(WAIT)?, Seen::Update(_)));
    Ok(())
}

#[test]
fn a_failed_load_does_not_end_a_replay() -> TestResult {
    let (connection, mut agent, events) = connect()?;
    let pending = connection.load_session(&LoadSessionRequest {
        session_id: session(),
        cwd: PathBuf::from("/home/user/project"),
        mcp_servers: Vec::<McpServer>::new(),
        config_options: Vec::new(),
    });
    let load = agent.receive()?;
    agent.send(&format!(
        r#"{{"jsonrpc":"2.0","id":{},"error":{{"code":-32002,"message":"missing"}}}}"#,
        load["id"]
    ))?;
    assert!(pending.wait_timeout(WAIT).is_err());
    assert!(events.recv_timeout(QUIET).is_err());
    Ok(())
}

#[test]
fn dropping_an_answered_but_unread_request_sends_no_cancel() {
    let waiters = Arc::new(Mutex::new(Waiters::default()));
    let (answered, answer) = sync_channel(1);
    waiters
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .wait_for(1, answered);
    let (outbox, lines) = sync_channel(1);
    let pending = Pending::<Value>::new(1, answer, Arc::clone(&waiters), outbox);
    let settled = waiters
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .settle(1, &Ok(json!({})));
    settled
        .waiter
        .unwrap_or_else(|| unreachable!("the waiter was pending"))
        .send(Ok(json!({})))
        .unwrap_or_else(|_| unreachable!("the pending answer is open"));
    drop(pending);
    assert!(lines.recv_timeout(QUIET).is_err());
}

#[test]
fn dropping_a_pending_request_does_not_block_on_a_full_outbox() -> TestResult {
    let waiters = Arc::new(Mutex::new(Waiters::default()));
    let (answered, answer) = sync_channel(1);
    waiters
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .wait_for(1, answered);
    let (outbox, lines) = sync_channel(1);
    outbox
        .try_send(Outgoing::Line("busy".to_owned()))
        .unwrap_or_else(|_| unreachable!("the outbox starts empty"));
    let pending = Pending::<Value>::new(1, answer, Arc::clone(&waiters), outbox);
    let (done, dropped) = sync_channel(1);
    thread::spawn(move || {
        drop(pending);
        done.send(()).unwrap_or_default();
    });
    dropped.recv_timeout(WAIT)?;
    match lines.recv_timeout(QUIET)? {
        Outgoing::Line(line) => assert_eq!(line, "busy"),
        Outgoing::Flush(_) => unreachable!("only a busy line was queued"),
    }
    assert!(lines.recv_timeout(QUIET).is_err());
    Ok(())
}
