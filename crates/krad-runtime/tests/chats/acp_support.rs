use krad_chat::{AcpConfig, AcpWanted, BusVars, LiveSession, Runner};
use krad_domain::{
    AcpAgent, AcpAgentStart, AgentPreset, EnvironmentData, EnvironmentName, ResumeId, RuntimeState,
    Settings, TerminalId, TerminalNode,
};
use krad_runtime::{
    EnvironmentsSetup, OwnRunner, Runtime, RuntimeHandle, RuntimeSetup, SettingsSetup,
};
use std::collections::HashMap;
use std::error::Error;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::chat_support::start_with;
use super::NoBuffers;

pub(super) const AGENT_ID: &str = "fake";
pub(super) const SESSIONS_SCRIPT: &str = "tests/fixtures/fake-harness/acp-sessions";
pub(super) const REPLAY_SCRIPT: &str = "tests/fixtures/fake-harness/acp-replay";
pub(super) const TITLE_SCRIPT: &str = "tests/fixtures/fake-harness/acp-title";
pub(super) const QUEUE_SCRIPT: &str = "tests/fixtures/fake-harness/acp-queue";
pub(super) const EMPTY_SCRIPT: &str = "tests/fixtures/fake-harness/acp-empty";
pub(super) const DELAYED_REPLAY_SCRIPT: &str = "tests/fixtures/fake-harness/acp-delayed-replay";
pub(super) const FAIL_REPLAY_SCRIPT: &str = "tests/fixtures/fake-harness/acp-fail-replay";
pub(super) const REFUSE_LOAD_SCRIPT: &str = "tests/fixtures/fake-harness/acp-refuse-load";
pub(super) const ANTIGRAVITY_SCRIPT: &str = "tests/fixtures/fake-harness/acp-antigravity";
pub(super) const SIGN_IN_SCRIPT: &str = "tests/fixtures/fake-harness/acp-signin-import";
pub(super) const SLOW_DELETE_SCRIPT: &str = "tests/fixtures/fake-harness/acp-slow-delete";
pub(super) const CONFIG_HOME_VAR: &str = "XDG_CONFIG_HOME";
pub(super) const LOG_VAR: &str = "KRAD_ACP_LOG";
pub(super) const STATE_VAR: &str = "KRAD_ACP_STATE";
pub(super) const WAIT: Duration = Duration::from_secs(10);

pub(super) fn wait_for_log(path: &Path, needle: &str) -> Result<(), Box<dyn Error>> {
    let deadline = Instant::now() + WAIT;
    loop {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        if text.contains(needle) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(format!("the log never held {needle}").into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub(super) struct ProcessEnv;

pub(super) fn set_var(_env: &mut ProcessEnv, var: &str, value: impl AsRef<OsStr>) {
    std::env::set_var(var, value);
}

pub(super) static PROCESS_ENV: Mutex<ProcessEnv> = Mutex::new(ProcessEnv);

pub(super) struct Folder(pub(super) PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

pub(super) fn folder(name: &str) -> Result<Folder, Box<dyn Error>> {
    let path = std::env::temp_dir().join(format!(
        "krad-{name}-{}-{}",
        std::process::id(),
        krad_domain::new_uuid()
    ));
    std::fs::create_dir_all(&path)?;
    Ok(Folder(path))
}

pub(super) fn script(relative: &str) -> Result<(PathBuf, AcpAgent), Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(relative)
        .canonicalize()?;
    let agent = AcpAgent {
        id: AGENT_ID.parse()?,
        name: "Fake".to_owned(),
        program: path.display().to_string(),
        args: Vec::new(),
        env: Vec::new(),
        terminal: None,
    };
    Ok((path, agent))
}

pub(super) fn main_name() -> EnvironmentName {
    EnvironmentName::new("main".to_owned())
}

pub(super) fn resume(text: &str) -> Result<ResumeId, Box<dyn Error>> {
    Ok(text.parse()?)
}

pub(super) fn runtime_with(
    settings: Settings,
    env: EnvironmentData,
    own_runner: Option<OwnRunner>,
) -> Result<RuntimeHandle, Box<dyn Error>> {
    Ok(Runtime::start(RuntimeSetup {
        environments: EnvironmentsSetup {
            state: RuntimeState {
                environments: vec![env],
                ..RuntimeState::default()
            },
            file: None,
        },
        settings: SettingsSetup {
            settings,
            file: None,
        },
        own_runner,
        ..RuntimeSetup::default()
    })?)
}

pub(super) fn settings_for(agent: AcpAgent) -> Result<Settings, Box<dyn Error>> {
    let mut settings = Settings::default();
    settings.acp.add_agent(agent)?;
    Ok(settings)
}

pub(super) fn snapshot_node(
    runtime: &RuntimeHandle,
    environment: &EnvironmentName,
    terminal: TerminalId,
) -> Result<Option<TerminalNode>, Box<dyn Error>> {
    let snapshot = futures::executor::block_on(runtime.snapshot(krad_protocol::Scope::Runtime))?;
    Ok(snapshot
        .environments
        .into_iter()
        .find(|env| &env.name == environment)
        .and_then(|env| env.nodes.into_iter().find(|node| node.id == terminal)))
}

pub(super) fn wait_for_title(
    runtime: &RuntimeHandle,
    terminal: TerminalId,
    wanted: &str,
) -> Result<(), Box<dyn Error>> {
    let deadline = Instant::now() + WAIT;
    loop {
        let title = snapshot_node(runtime, &main_name(), terminal)?.map(|node| node.title);
        if title.as_deref() == Some(wanted) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(format!("the node title stayed {title:?}").into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub(super) fn acp_start(
    script_path: PathBuf,
    agent: AcpAgent,
    cwd: PathBuf,
    session: LiveSession,
) -> krad_runtime::ChatStart {
    let harness = AgentPreset::Acp(agent.id);
    let config = AcpConfig {
        runner: Runner::Native(script_path),
        agent: AcpAgentStart {
            agent,
            secrets: HashMap::new(),
        },
        cwd,
        mcp: Vec::new(),
        bus_vars: BusVars::default(),
        buffers: Arc::new(NoBuffers),
        model: None,
        wanted: AcpWanted::default(),
        permission: None,
        system_prompt: None,
        trusted_commands: Vec::new(),
        import_history: false,
    };
    start_with(
        harness,
        krad_runtime::ChatLaunch::Acp(Box::new(config)),
        session,
    )
}
