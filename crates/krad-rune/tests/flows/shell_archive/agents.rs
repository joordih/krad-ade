use super::*;
use krad_client::InProcess;
use krad_domain::{
    AcpAgent, AgentPreset, ArchivedChat, ChatBookmarks, ChatCheckpoints, ChatChoice, ChatHome,
    EnvironmentData, EnvironmentName, LooseChat, Settings, TerminalId,
};
use krad_protocol::Scope;
use krad_runtime::{Runtime as Engine, RuntimeSetup, SettingsSetup};
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

const AGENT_ID: &str = "fake";
const SESSIONS_SCRIPT: &str = "../krad-runtime/tests/fixtures/fake-harness/acp-sessions";

fn config_home() -> &'static std::path::PathBuf {
    static HOME: OnceLock<std::path::PathBuf> = OnceLock::new();
    HOME.get_or_init(|| {
        let path =
            std::env::temp_dir().join(format!("krad-ui-archive-agents-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&path);
        std::env::set_var("XDG_CONFIG_HOME", &path);
        path
    })
}

fn script(name: &str) -> std::result::Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    Ok(Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(SESSIONS_SCRIPT.replace("acp-sessions", name))
        .canonicalize()?)
}

fn fake_agent(
    script: &Path,
    extra: &[&str],
) -> std::result::Result<AcpAgent, Box<dyn std::error::Error>> {
    let mut args = vec![script.display().to_string()];
    args.extend(extra.iter().map(|arg| (*arg).to_owned()));
    Ok(AcpAgent {
        id: AGENT_ID.parse()?,
        name: "Fake".to_owned(),
        program: "sh".to_owned(),
        args,
        env: Vec::new(),
        terminal: None,
    })
}

fn environment() -> EnvironmentData {
    let mut env = EnvironmentData::empty(EnvironmentName::new("office".to_owned()));
    env.add_group(std::env::temp_dir(), None);
    env
}

fn archived_chat(env: &mut EnvironmentData, resume: &str) -> Result {
    let group = env
        .groups
        .first()
        .map(|group| group.id)
        .ok_or("the project has a group")?;
    env.archive.chats.push(LooseChat {
        group,
        home: ChatHome::Gone,
        session_name: "Old".to_owned(),
        closed: SystemTime::now(),
        chat: ArchivedChat {
            terminal: TerminalId(9),
            title: "Old chat".to_owned(),
            harness: AgentPreset::ClaudeCode,
            resume: resume.parse()?,
            choice: ChatChoice::default(),
            bookmarks: ChatBookmarks::default(),
            checkpoints: ChatCheckpoints::default(),
        },
    });
    Ok(())
}

fn started(
    env: EnvironmentData,
    agent: AcpAgent,
) -> std::result::Result<(InProcess, Runtime<State>), Box<dyn std::error::Error>> {
    let _ = config_home();
    let mut settings = Settings::default();
    settings.acp.add_agent(agent)?;
    let client = InProcess::new(Engine::start(RuntimeSetup {
        environments: krad_runtime::EnvironmentsSetup {
            state: krad_domain::RuntimeState {
                environments: vec![env.clone()],
                ..krad_domain::RuntimeState::default()
            },
            file: None,
        },
        settings: SettingsSetup {
            settings,
            file: None,
        },
        ..RuntimeSetup::default()
    })?);
    let mut bridge = Bridge::for_client(client.clone())?;
    bridge.set_archive_agents(vec![(AGENT_ID.parse()?, "Fake".to_owned())]);
    let rt = scene(env, bridge);
    Ok((client, rt))
}

fn poll(rt: &mut Runtime<State>) {
    rt.update(|s, tx| {
        let key = s.home.chat_key();
        s.home.bridge.poll(&mut s.home.chat, key, true);
        s.home.poll_archive(tx);
    });
    rt.frame(FRAME);
}

fn wait_until(rt: &mut Runtime<State>, mut done: impl FnMut(&State) -> bool) -> Result {
    let start = Instant::now();
    loop {
        poll(rt);
        if done(&rt.state) {
            return Ok(());
        }
        if start.elapsed() > Duration::from_secs(10) {
            return Err("the archive did not settle".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn open_agents(rt: &mut Runtime<State>) -> Result {
    wait_until(rt, |s| s.home.bridge.connected())?;
    open(rt);
    assert!(matches!(rt.state.home.archive.sessions, Load::Idle));
    press(rt, "archive-tab-agents");
    wait_until(rt, |s| matches!(s.home.archive.sessions, Load::Ready(_)))
}

#[test]
fn agent_sessions_list_opens_on_demand_leaves_used_ones_out_and_deletes() -> Result {
    let mut env = environment();
    archived_chat(&mut env, "sess_used")?;
    let (_, mut rt) = started(env, fake_agent(&script("acp-sessions")?, &[])?)?;
    let used: krad_domain::ResumeId = "sess_used".parse()?;
    wait_until(&mut rt, |s| s.home.bridge.resume_in_use("office", &used))?;
    open_agents(&mut rt)?;
    assert!(rt.find("agent-session-open-0").is_some());
    assert!(rt.find("agent-session-open-1").is_none());
    assert!(rt.find("agent-session-delete-0").is_some());
    press(&mut rt, "agent-session-delete-0");
    assert!(rt
        .state
        .home
        .archive
        .confirmation
        .as_ref()
        .is_some_and(|confirmation| confirmation.detail.contains("agent's own history")));
    press(&mut rt, "archive-confirm");
    wait_until(&mut rt, |s| {
        !matches!(s.home.archive.deleting, Load::Pending(_))
            && s.home.archive.confirmation.is_none()
    })?;
    assert!(rt.find("agent-session-open-0").is_none());
    assert!(rt.find("archive-agent-empty").is_some());
    Ok(())
}

#[test]
fn opening_an_agent_session_creates_a_resumed_chat_tab() -> Result {
    let (client, mut rt) = started(environment(), fake_agent(&script("acp-sessions")?, &[])?)?;
    open_agents(&mut rt)?;
    press(&mut rt, "agent-session-open-0");
    wait_until(&mut rt, |s| {
        s.home.page == Page::Session
            && s.home.tab_session().is_some()
            && !matches!(s.home.archive.opening, Load::Pending(_))
    })?;
    assert_eq!(rt.state.home.archive.error(), None);
    let session = rt.state.home.tab_session().ok_or("missing session")?;
    assert_eq!(session.panes.len(), 1);
    let snapshot = client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(Duration::from_secs(5))?;
    let node = snapshot
        .environments
        .into_iter()
        .find(|env| env.name.as_str() == "office")
        .and_then(|env| {
            env.nodes
                .into_iter()
                .find(|node| node.id == session.panes[0].id)
        })
        .ok_or("missing chat node")?;
    assert_eq!(node.harness, Some(AgentPreset::Acp(AGENT_ID.parse()?)));
    assert_eq!(
        node.resume.as_ref().map(krad_domain::ResumeId::as_str),
        Some("sess_used")
    );
    Ok(())
}

#[test]
fn closing_the_popup_drops_a_late_agent_sessions_answer() -> Result {
    let (_, mut rt) = started(
        environment(),
        fake_agent(&script("acp-sessions")?, &["slow"])?,
    )?;
    wait_until(&mut rt, |s| s.home.bridge.connected())?;
    open(&mut rt);
    press(&mut rt, "archive-tab-agents");
    rt.update(|s, tx| s.home.dismiss_archive(tx));
    rt.frame(FRAME);
    assert!(matches!(rt.state.home.archive.sessions, Load::Idle));
    std::thread::sleep(Duration::from_millis(500));
    poll(&mut rt);
    assert!(matches!(rt.state.home.archive.sessions, Load::Idle));
    assert!(matches!(rt.state.home.menu, Menu::Closed));
    Ok(())
}
