use super::super::TestProfile;
use crate::runtime::chat::commands::{self, Conversation};
use crate::runtime::connection::{connect_in, Connection, SETTLE_TIMEOUT};
use krad_domain::{
    AgentPreset, ChatChoice, EnvironmentData, EnvironmentName, ResumeId, Settings, TerminalId,
};
use krad_protocol::{Command, EnvironmentCommand, Reply, Scope};
use krad_store::{settings_file_in, LayoutFile};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const ENVIRONMENT: &str = "workspace";
const PROJECT: &str = "project";
const FAKE_CLAUDE: &str = "../krad-runtime/tests/fixtures/fake-harness/claude-bullets";
const REPORTED_SESSION: &str = "0b7c3a52-9f1e-4d2a-8c6b-1f2e3d4c5b6a";
const FIRST_MESSAGE: &str = "Why does it race?";
const WAIT: Duration = Duration::from_secs(15);
const POLL: Duration = Duration::from_millis(20);

fn fake_claude_settings() -> Result<Settings, Box<dyn Error>> {
    let program = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(FAKE_CLAUDE)
        .canonicalize()?;
    let mut settings = Settings::default();
    settings.harness_commands.insert(
        AgentPreset::ClaudeCode,
        program.to_string_lossy().into_owned(),
    );
    Ok(settings)
}

fn reconnect(dir: &TestProfile) -> Result<Connection, Box<dyn Error>> {
    dir.wait_for_shutdown()?;
    Ok(connect_in(&dir.0)?.ok_or("busy")?)
}

fn open_workspace(connection: &Connection, project: PathBuf) -> Result<(), Box<dyn Error>> {
    let handle = connection.client.handle();
    let mut env = EnvironmentData::empty(EnvironmentName::new(ENVIRONMENT.into()));
    env.add_group(project, None);
    let command = Command::Environments(EnvironmentCommand::Open {
        environment: Box::new(env),
    });
    let reply = handle
        .send(handle.next_request(), command)
        .wait_timeout(SETTLE_TIMEOUT)?;
    assert_eq!(reply, Reply::Accepted);
    Ok(())
}

fn live_resume(
    connection: &Connection,
    id: TerminalId,
) -> Result<Option<ResumeId>, Box<dyn Error>> {
    let snapshot = connection
        .client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(SETTLE_TIMEOUT)?;
    Ok(snapshot
        .environments
        .iter()
        .find(|env| env.name.as_str() == ENVIRONMENT)
        .and_then(|env| env.nodes.iter().find(|node| node.id == id))
        .and_then(|node| node.resume.clone()))
}

fn wait_for_resume(connection: &Connection, id: TerminalId) -> Result<ResumeId, Box<dyn Error>> {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(resume) = live_resume(connection, id)? {
            return Ok(resume);
        }
        if Instant::now() >= deadline {
            return Err("the runtime never kept the reported session".into());
        }
        std::thread::sleep(POLL);
    }
}

fn saved_resume(dir: &Path, id: TerminalId) -> Result<Option<ResumeId>, Box<dyn Error>> {
    let (layout, _) = crate::runtime::profile::read_layout(dir)?;
    Ok(layout
        .state
        .environments
        .iter()
        .find(|env| env.name.as_str() == ENVIRONMENT)
        .ok_or("missing workspace")?
        .nodes
        .iter()
        .find(|node| node.id == id)
        .ok_or("missing chat")?
        .resume
        .clone())
}

fn workspace(dir: &TestProfile) -> Result<Connection, Box<dyn Error>> {
    let project = dir.0.join(PROJECT);
    fs::create_dir(&project)?;
    fs::write(
        settings_file_in(&dir.0),
        serde_json::to_vec(&fake_claude_settings()?)?,
    )?;
    let connection = connect_in(&dir.0)?.ok_or("busy")?;
    open_workspace(&connection, project)?;
    Ok(connection)
}

fn first_send(dir: &TestProfile) -> Result<(TerminalId, ResumeId), Box<dyn Error>> {
    let connection = workspace(dir)?;
    let project = dir.0.join(PROJECT);
    let (created, id) = crate::runtime::mutations::create(
        &connection.client,
        ENVIRONMENT,
        &project,
        AgentPreset::ClaudeCode,
        ChatChoice::default(),
    )?;
    connection
        .client
        .handle()
        .settle()
        .wait_timeout(SETTLE_TIMEOUT)?;
    assert_eq!(saved_resume(&dir.0, id)?, None);
    commands::send(
        &connection.client,
        &created,
        id,
        FIRST_MESSAGE,
        Conversation::New,
    )?;
    let resume = wait_for_resume(&connection, id)?;
    assert_eq!(resume.as_str(), REPORTED_SESSION);
    drop(connection);
    Ok((id, resume))
}

#[test]
fn first_send_keeps_the_resume_id_across_a_restart() -> Result<(), Box<dyn Error>> {
    let dir = TestProfile::create()?;
    let (id, resume) = first_send(&dir)?;
    dir.wait_for_shutdown()?;
    assert_eq!(saved_resume(&dir.0, id)?, Some(resume.clone()));
    let reopened = reconnect(&dir)?;
    assert_eq!(live_resume(&reopened, id)?, Some(resume));
    Ok(())
}

#[test]
fn reopening_a_resumed_chat_writes_nothing() -> Result<(), Box<dyn Error>> {
    let dir = TestProfile::create()?;
    let (id, resume) = first_send(&dir)?;
    let reopened = reconnect(&dir)?;
    assert_eq!(live_resume(&reopened, id)?, Some(resume));
    let state = LayoutFile::State.path_in(&dir.0);
    let before = fs::read(&state)?;
    let snapshot = reopened
        .client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(SETTLE_TIMEOUT)?;
    let env = snapshot
        .environments
        .iter()
        .find(|env| env.name.as_str() == ENVIRONMENT)
        .ok_or("missing workspace")?;
    commands::open(&reopened.client, env, id)?;
    reopened
        .client
        .handle()
        .settle()
        .wait_timeout(SETTLE_TIMEOUT)?;
    drop(reopened);
    dir.wait_for_shutdown()?;
    assert_eq!(fs::read(&state)?, before);
    Ok(())
}

#[test]
fn changing_an_open_chat_keeps_its_model_effort_and_resume() -> Result<(), Box<dyn Error>> {
    use krad_domain::{Effort, ModelId};
    use krad_protocol::{AgentRef, ChatCommand};

    let dir = TestProfile::create()?;
    let (id, resume) = first_send(&dir)?;
    let connection = reconnect(&dir)?;
    let client = &connection.client;
    let mut environments = client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(SETTLE_TIMEOUT)?
        .environments;
    let env = environments.first().ok_or("missing workspace")?;
    let chat = AgentRef {
        environment: env.name.clone(),
        terminal: id,
    };
    let session = env.session_of(id).ok_or("missing session")?;
    let other_choice = ChatChoice {
        model: ModelId::parse("opus"),
        ..ChatChoice::default()
    };
    let (updated, other) = crate::runtime::mutations::add(
        client,
        ENVIRONMENT,
        &dir.0.join(PROJECT),
        session,
        AgentPreset::ClaudeCode,
        other_choice.clone(),
    )?;
    environments = vec![updated];
    let model = ModelId::parse("sonnet").ok_or("invalid model")?;
    let select = ChatCommand::SetModel {
        chat: chat.clone(),
        model: model.clone(),
    };
    assert!(commands::configure(client, &mut environments, select.clone()).is_err());
    let env = environments.first().ok_or("missing workspace")?;
    commands::open(client, env, id)?;
    commands::configure(client, &mut environments, select)?;
    commands::configure(
        client,
        &mut environments,
        ChatCommand::SetEffort {
            chat,
            effort: Some(Effort::High),
        },
    )?;
    drop(connection);
    let reopened = reconnect(&dir)?;
    let snapshot = reopened
        .client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(SETTLE_TIMEOUT)?;
    let tab = |terminal| {
        snapshot
            .environments
            .iter()
            .flat_map(|env| &env.nodes)
            .find(|node| node.id == terminal)
            .ok_or("missing chat")
    };
    assert_eq!(tab(other)?.choice, other_choice);
    let node = tab(id)?;
    assert_eq!(node.choice.model, Some(model));
    assert_eq!(node.choice.effort, Some(Effort::High));
    assert_eq!(node.resume, Some(resume));
    Ok(())
}

#[test]
fn sending_from_a_new_tab_resumes_only_that_tab_after_restart() -> Result<(), Box<dyn Error>> {
    use krad_domain::{ModelId, PermissionMode};
    let dir = TestProfile::create()?;
    let connection = workspace(&dir)?;
    let client = &connection.client;
    let project = dir.0.join(PROJECT);
    let model = ModelId::parse("sonnet").ok_or("invalid model")?;
    let (env, first) = crate::runtime::mutations::create(
        client,
        ENVIRONMENT,
        &project,
        AgentPreset::ClaudeCode,
        ChatChoice {
            model: Some(model.clone()),
            mode: Some(PermissionMode::Auto),
            ..ChatChoice::default()
        },
    )?;
    let session = env.session_of(first).ok_or("missing session")?;
    let mut draft = crate::features::chat::start::Model::default();
    draft.follow_chat(AgentPreset::ClaudeCode, Some(model.clone()));
    let (agent, choice) = (draft.harness, draft.chat_choice(&[]));
    let (updated, second) =
        crate::runtime::mutations::add(client, ENVIRONMENT, &project, session, agent, choice)?;
    commands::open(client, &updated, second)?;
    client.handle().settle().wait_timeout(SETTLE_TIMEOUT)?;
    assert_eq!(saved_resume(&dir.0, second)?, None);
    commands::send(
        client,
        &updated,
        second,
        FIRST_MESSAGE,
        Conversation::Existing,
    )?;
    let resume = wait_for_resume(&connection, second)?;
    drop(connection);
    let reopened = reconnect(&dir)?;
    assert_eq!(live_resume(&reopened, first)?, None);
    assert_eq!(live_resume(&reopened, second)?, Some(resume));
    let snapshot = reopened
        .client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(SETTLE_TIMEOUT)?;
    let saved = snapshot.environments.first().ok_or("missing workspace")?;
    assert_eq!(saved.session_of(first), Some(session));
    assert_eq!(saved.session_of(second), Some(session));
    let tab = saved
        .nodes
        .iter()
        .find(|node| node.id == second)
        .ok_or("missing tab")?;
    assert_eq!(tab.choice.model, Some(model));
    assert_eq!(tab.choice.mode, Some(PermissionMode::Manual));
    Ok(())
}
