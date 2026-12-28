use futures::executor::block_on;
use futures::StreamExt as _;
use krad_chat::new_session_id;
use krad_domain::{
    AcpAgent, AcpAgentId, AcpSettings, AcpWanted, AgentPreset, ChatMessage, EnvironmentData,
    EnvironmentName, LiveSession, PermissionMode, RuntimeState, Settings, Speaker, TerminalId,
    WorkerReport,
};
use krad_protocol::{AgentRef, ChatCommand, ChatOpen, Command, EventKind, Feed, Reply, Scope};
use krad_runtime::{
    BusSetup, EnvironmentsSetup, EventReceiver, Runtime, RuntimeHandle, RuntimeSetup, SettingsSetup,
};
use std::error::Error;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub(super) type TestResult = Result<(), Box<dyn Error>>;

pub(super) const ENVIRONMENT: &str = "main";
pub(super) const LEAD: TerminalId = TerminalId(1);
pub(super) const BESIDE: TerminalId = TerminalId(2);
const FAKE_CLAUDE: &str = "../krad-chat/tests/fixtures/fake-harness/claude";
const FAKE_CODEX: &str = "../krad-chat/tests/fixtures/fake-harness/codex";
const NEVER_ENDS: &str = r#"#!/bin/sh
while IFS= read -r line; do
    case "$line" in
        *'"type":"user"'*) echo '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Looking."}]},"session_id":"0b7c3a52-9f1e-4d2a-8c6b-1f2e3d4c5b6a"}' ;;
    esac
done
"#;
const STOPS_WHEN_TOLD: &str = r#"#!/bin/sh
while IFS= read -r line; do
    case "$line" in
        *'"subtype":"interrupt"'*) echo '{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["[ede_diagnostic] result_type=user"],"session_id":"0b7c3a52-9f1e-4d2a-8c6b-1f2e3d4c5b6a"}' ;;
        *'"type":"user"'*'Your role'* | *'"type":"user"'*'subagent'*) echo '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Looking."}]},"session_id":"0b7c3a52-9f1e-4d2a-8c6b-1f2e3d4c5b6a"}' ;;
    esac
done
"#;
const FAKE_FOLDER: &str = r#"recording="$(dirname "$0")""#;
const FIRST_METHOD: &str = "        initialize)";
const LISTS_MODELS: &str = r#"        model/list) sleep 1; printf '{"jsonrpc":"2.0","id":%s,"result":{"data":[{"id":"gpt-6-luna","displayName":"GPT-6-Luna"}]}}\n' "$id" ;;"#;
const ACP_WITH_MODELS: &str = r#"#!/bin/sh
while IFS= read -r line; do
    id="$(printf '%s' "$line" | sed -n 's/^{"jsonrpc":"2.0","id":\([0-9]*\),.*/\1/p')"
    case "$line" in
        *'"method":"initialize"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":1,"agentCapabilities":{},"authMethods":[]}}\n' "$id" ;;
        *'"method":"session/new"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"sessionId":"sess_1","models":{"currentModelId":"neon-1","availableModels":[{"modelId":"neon-1","name":"Gemini Neon"},{"modelId":"carbon-1","name":"Gemini Carbon"}]}}}\n' "$id" ;;
        *'"id":'*) printf '{"jsonrpc":"2.0","id":%s,"result":{}}\n' "$id" ;;
    esac
done
"#;
pub(super) const FAKE_ACP: &str = "fake-acp";
const RUNNABLE: u32 = 0o755;
const WAIT: Duration = Duration::from_secs(10);
const TIMED_OUT: &str = "the awaited event never came";

pub(super) struct Lead {
    pub(super) handle: RuntimeHandle,
    pub(super) events: EventReceiver,
    root: PathBuf,
}

impl Drop for Lead {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.root));
    }
}

pub(super) fn chat(terminal: TerminalId) -> AgentRef {
    AgentRef {
        environment: EnvironmentName::new(ENVIRONMENT.to_owned()),
        terminal,
    }
}

fn environment(root: &Path) -> Result<EnvironmentData, Box<dyn Error>> {
    let mut data = EnvironmentData::empty(EnvironmentName::new(ENVIRONMENT.to_owned()));
    let group = data.add_group(root.to_path_buf(), None);
    data.nodes = vec![serde_json::from_value(serde_json::json!({
        "id": LEAD.0, "title": "lead", "state": "Idle", "kind": "Chat", "group": group.0
    }))?];
    data.nodes[0].harness = Some(AgentPreset::ClaudeCode);
    data.next_id = LEAD.0 + 1;
    data.enter_sessions();
    Ok(data)
}

fn fresh_root(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let root = std::env::temp_dir().join(format!(
        "krad-subagents-{name}-{}",
        new_session_id().as_str()
    ));
    std::fs::create_dir_all(&root)?;
    Ok(root)
}

fn fixture(program: &str) -> Result<String, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(program)
        .canonicalize()?;
    Ok(path.to_string_lossy().into_owned())
}

fn slowly_listing(root: &Path) -> Result<String, Box<dyn Error>> {
    let fake = PathBuf::from(fixture(FAKE_CODEX)?);
    let folder = fake.parent().ok_or("the fake has no folder")?;
    let script = std::fs::read_to_string(&fake)?
        .replace(FAKE_FOLDER, &format!("recording=\"{}\"", folder.display()))
        .replace(FIRST_METHOD, &format!("{LISTS_MODELS}\n{FIRST_METHOD}"));
    runnable(&root.join("codex"), &script)
}

fn never_ending(root: &Path) -> Result<String, Box<dyn Error>> {
    runnable(&root.join("claude"), NEVER_ENDS)
}

fn stopping(root: &Path) -> Result<String, Box<dyn Error>> {
    runnable(&root.join("claude"), STOPS_WHEN_TOLD)
}

fn runnable(program: &Path, script: &str) -> Result<String, Box<dyn Error>> {
    std::fs::write(program, script)?;
    std::fs::set_permissions(program, std::fs::Permissions::from_mode(RUNNABLE))?;
    Ok(program.to_string_lossy().into_owned())
}

impl Lead {
    pub(super) fn start(name: &str) -> Result<Self, Box<dyn Error>> {
        Self::start_on(name, |_| Ok((fixture(FAKE_CLAUDE)?, fixture(FAKE_CODEX)?)))
    }

    pub(super) fn start_never_ending(name: &str) -> Result<Self, Box<dyn Error>> {
        Self::start_on(name, |root| Ok((never_ending(root)?, fixture(FAKE_CODEX)?)))
    }

    pub(super) fn start_slowly_listing(name: &str) -> Result<Self, Box<dyn Error>> {
        Self::start_on(name, |root| {
            Ok((fixture(FAKE_CLAUDE)?, slowly_listing(root)?))
        })
    }

    pub(super) fn start_with_acp(name: &str) -> Result<Self, Box<dyn Error>> {
        let root = fresh_root(name)?;
        let agent = AcpAgent {
            id: FAKE_ACP.parse::<AcpAgentId>()?,
            name: "Fake".to_owned(),
            program: runnable(&root.join(FAKE_ACP), ACP_WITH_MODELS)?,
            args: Vec::new(),
            env: Vec::new(),
            terminal: None,
        };
        let data = environment(&root)?;
        let settings = Settings {
            acp: AcpSettings {
                agents: vec![agent],
            },
            ..Settings::default()
        };
        let programs = (fixture(FAKE_CLAUDE)?, fixture(FAKE_CODEX)?);
        Self::start_in(root, data, programs, settings)
    }

    pub(super) fn start_stopping(name: &str) -> Result<Self, Box<dyn Error>> {
        Self::start_on(name, |root| Ok((stopping(root)?, fixture(FAKE_CODEX)?)))
    }

    pub(super) fn start_beside(repo: &Path) -> Result<Self, Box<dyn Error>> {
        let mut data = environment(repo)?;
        let mut beside = data.nodes[0].clone();
        beside.id = BESIDE;
        "beside".clone_into(&mut beside.title);
        data.nodes.push(beside);
        data.next_id = BESIDE.0 + 1;
        data.enter_sessions();
        let programs = (fixture(FAKE_CLAUDE)?, fixture(FAKE_CODEX)?);
        let lead = Self::start_with(repo.to_path_buf(), data, programs)?;
        lead.open(BESIDE)?;
        Ok(lead)
    }

    fn start_on(
        name: &str,
        programs: impl FnOnce(&Path) -> Result<(String, String), Box<dyn Error>>,
    ) -> Result<Self, Box<dyn Error>> {
        let root = fresh_root(name)?;
        let programs = programs(&root)?;
        let data = environment(&root)?;
        Self::start_with(root, data, programs)
    }

    fn start_with(
        root: PathBuf,
        data: EnvironmentData,
        programs: (String, String),
    ) -> Result<Self, Box<dyn Error>> {
        Self::start_in(root, data, programs, Settings::default())
    }

    fn start_in(
        root: PathBuf,
        data: EnvironmentData,
        (claude, codex): (String, String),
        mut settings: Settings,
    ) -> Result<Self, Box<dyn Error>> {
        settings.harness_commands.extend([
            (AgentPreset::ClaudeCode, claude),
            (AgentPreset::Codex, codex),
        ]);
        let handle = Runtime::start(RuntimeSetup {
            bus: Some(BusSetup::default()),
            environments: EnvironmentsSetup {
                state: RuntimeState {
                    environments: vec![data],
                    ..RuntimeState::default()
                },
                file: None,
            },
            settings: SettingsSetup {
                settings,
                file: None,
            },
            ..RuntimeSetup::default()
        })?;
        let events = handle.subscribe();
        let lead = Self {
            handle,
            events,
            root,
        };
        lead.open(LEAD)?;
        Ok(lead)
    }

    fn open(&self, terminal: TerminalId) -> TestResult {
        self.accepted(Command::Chat(ChatCommand::Open {
            chat: chat(terminal),
            start: Box::new(ChatOpen {
                harness: AgentPreset::ClaudeCode,
                model: None,
                effort: None,
                permission_mode: Some(PermissionMode::Auto),
                mcp_servers: None,
                acp: AcpWanted::default(),
                session: LiveSession::Start(new_session_id()),
                messages: Vec::new(),
                notices: Vec::new(),
            }),
        }))
    }

    pub(super) fn accepted(&self, command: Command) -> TestResult {
        let reply = block_on(self.handle.send(self.handle.next_request(), command))?;
        assert_eq!(reply, Reply::Accepted);
        Ok(())
    }

    pub(super) fn until(&mut self, wanted: impl Fn(&EventKind) -> bool) -> TestResult {
        let deadline = Instant::now() + WAIT;
        while Instant::now() < deadline {
            match block_on(self.events.next()) {
                Some(Feed::Event(event)) if wanted(&event.kind) => return Ok(()),
                Some(_) => {}
                None => break,
            }
        }
        Err(TIMED_OUT.into())
    }

    pub(super) fn data(&self) -> Result<EnvironmentData, Box<dyn Error>> {
        Ok(block_on(self.handle.snapshot(Scope::Runtime))?
            .environments
            .into_iter()
            .next()
            .ok_or("the runtime lost the environment")?)
    }

    pub(super) fn messages(&self, of: TerminalId) -> Result<Vec<ChatMessage>, Box<dyn Error>> {
        Ok(block_on(self.handle.snapshot(Scope::Runtime))?
            .chats
            .into_iter()
            .find(|summary| summary.tail.chat == chat(of))
            .map_or_default(|summary| summary.tail.messages))
    }

    pub(super) fn first_prompt(&self, of: TerminalId) -> Result<String, Box<dyn Error>> {
        self.messages(of)?
            .into_iter()
            .find(|message| message.speaker == Speaker::User)
            .map(|message| message.text)
            .ok_or_else(|| "the subagent got no task".into())
    }

    pub(super) fn reports(&self) -> Result<Vec<WorkerReport>, Box<dyn Error>> {
        self.reports_to(LEAD)
    }

    pub(super) fn reports_to(&self, chat: TerminalId) -> Result<Vec<WorkerReport>, Box<dyn Error>> {
        Ok(self
            .messages(chat)?
            .iter()
            .filter(|message| message.speaker == Speaker::User)
            .flat_map(|message| WorkerReport::parse(&message.text))
            .collect())
    }

    pub(super) fn until_reported(&mut self, workers: &[u64]) -> TestResult {
        self.until_reported_to(LEAD, workers)
    }

    pub(super) fn until_reported_to(&mut self, lead: TerminalId, workers: &[u64]) -> TestResult {
        let deadline = Instant::now() + WAIT;
        while Instant::now() < deadline {
            let told = self.reports_to(lead)?;
            if workers
                .iter()
                .all(|worker| told.iter().any(|report| report.worker.0 == *worker))
            {
                return Ok(());
            }
            self.until(|kind| {
                matches!(kind, EventKind::ChatMessageAdded { chat: at, .. } if *at == chat(lead))
            })?;
        }
        Err(TIMED_OUT.into())
    }

    pub(super) fn session_name(&self, of: TerminalId) -> Result<String, Box<dyn Error>> {
        let data = self.data()?;
        let session = data
            .session_of(of)
            .and_then(|session| data.session(session))
            .ok_or("the subagent has no session")?;
        Ok(session.name.clone())
    }
}
