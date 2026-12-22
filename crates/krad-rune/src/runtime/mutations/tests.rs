use super::*;
use krad_domain::{CloudPlacement, CloudRunnerId, EnvironmentName, Host, SessionSpec};
use krad_runtime::{Runtime, RuntimeSetup};
use std::io;

const ENV: &str = "test-workspace";
const PROVIDER: AgentPreset = AgentPreset::Codex;

fn environment() -> EnvironmentData {
    let mut data = EnvironmentData::empty(EnvironmentName::new(ENV.to_owned()));
    data.add_group(std::env::temp_dir(), None);
    data
}

fn runtime(env: EnvironmentData) -> io::Result<InProcess> {
    let mut setup = RuntimeSetup::default();
    setup.environments.state.environments.push(env);
    Ok(InProcess::new(Runtime::start(setup)?))
}

#[test]
fn first_terminal_requires_an_empty_project_and_stays_idle(
) -> Result<(), Box<dyn std::error::Error>> {
    let client = runtime(environment())?;
    let root = std::env::temp_dir();
    let (data, id) = create_terminal(&client, ENV.into(), &root)?;
    assert_eq!(data.sessions.len(), 1);
    assert_eq!(data.session_of(id), data.active_session);
    assert_eq!(data.session_chats().len(), 0);
    assert_eq!(data.nodes[0].kind, NodeKind::Terminal);
    assert_eq!(data.nodes[0].harness, None);
    assert!(create_terminal(&client, ENV.into(), &root).is_err());
    let state = client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(TIMEOUT)?;
    assert_eq!(state.environments[0].sessions.len(), 1);
    assert_eq!(state.environments[0].nodes.len(), 1);
    assert_eq!(state.terminals.len(), 0);
    assert_eq!(state.chats.len(), 0);
    Ok(())
}

#[test]
fn adding_a_terminal_does_not_launch_it_or_duplicate_it() -> Result<(), Box<dyn std::error::Error>>
{
    let client = runtime(environment())?;
    let root = std::env::temp_dir();
    let (data, chat) = create(&client, ENV, &root, PROVIDER, ChatChoice::default())?;
    let session = data.active_session.ok_or("missing session")?;
    let (with_shell, id) = add_terminal(&client, ENV, &root, session, None)?;
    assert_eq!(with_shell.session_of(id), Some(session));
    assert_eq!(with_shell.session_chats(), [chat]);
    assert!(add_terminal(&client, ENV, &root, session, None).is_err());
    let state = client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(TIMEOUT)?;
    assert_eq!(state.terminals.len(), 0);
    assert_eq!(state.environments[0].nodes.len(), 2);
    Ok(())
}

#[test]
fn new_chat_gets_its_own_session_without_starting_a_provider(
) -> Result<(), Box<dyn std::error::Error>> {
    let client = runtime(environment())?;
    let root = std::env::temp_dir();
    let (first, id) = create(&client, ENV, &root, PROVIDER, ChatChoice::default())?;
    let choice = ChatChoice {
        model: krad_domain::ModelId::parse("test-model"),
        mode: Some(krad_domain::PermissionMode::Manual),
        ..Default::default()
    };
    let (second, next) = create(&client, ENV, &root, AgentPreset::ClaudeCode, choice.clone())?;
    assert_ne!(id, next);
    assert_eq!(first.session_chats(), [id]);
    assert_eq!(second.session_chats(), [next]);
    assert_eq!(second.sessions.len(), 2);
    assert_eq!(second.session_of(id), first.active_session);
    assert_ne!(first.active_session, second.active_session);
    let node = second
        .nodes
        .iter()
        .find(|node| node.id == next)
        .ok_or("missing chat")?;
    assert_eq!(node.choice, choice);
    assert_eq!(node.kind, NodeKind::Chat);
    assert_eq!(node.harness, Some(AgentPreset::ClaudeCode));
    assert_eq!(node.state, AgentState::Idle);
    assert!(node.resume.is_none());
    let state = client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(TIMEOUT)?;
    assert_eq!(state.chats.len(), 0);
    assert_eq!(state.terminals.len(), 0);
    Ok(())
}

#[test]
fn added_chat_joins_the_chosen_session_and_keeps_its_siblings(
) -> Result<(), Box<dyn std::error::Error>> {
    let client = runtime(environment())?;
    let root = std::env::temp_dir();
    let (first, id) = create(&client, ENV, &root, PROVIDER, ChatChoice::default())?;
    let target = first.active_session.ok_or("missing session")?;
    let (other, _) = create(&client, ENV, &root, PROVIDER, ChatChoice::default())?;
    assert_ne!(other.active_session, Some(target));
    let (added, next) = add(&client, ENV, &root, target, PROVIDER, ChatChoice::default())?;
    assert_eq!(added.sessions.len(), 2);
    assert_eq!(added.active_session, Some(target));
    assert_eq!(added.session_of(next), Some(target));
    assert_eq!(added.session_chats(), [id, next]);
    let (again, last) = add(&client, ENV, &root, target, PROVIDER, ChatChoice::default())?;
    assert_eq!(again.session_chats(), [id, next, last]);
    assert_eq!(again.sessions.len(), 2);
    Ok(())
}

#[test]
fn adding_to_a_missing_or_cloud_session_opens_nothing() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir();
    let client = runtime(environment())?;
    let (_, _) = create(&client, ENV, &root, PROVIDER, ChatChoice::default())?;
    let missing = krad_domain::SessionId(u64::MAX - 1);
    assert!(add(
        &client,
        ENV,
        &root,
        missing,
        PROVIDER,
        ChatChoice::default()
    )
    .is_err());
    assert_eq!(snapshot(&client, ENV.into(), PROVIDER)?.nodes.len(), 1);
    let mut cloud = environment();
    let session = cloud.new_session(Some(cloud.groups[0].id), SessionSpec::default());
    cloud.sessions[0].cloud = Some(CloudPlacement {
        runner: CloudRunnerId(1),
        repo_dir: "repo".into(),
        worktree: "tree".into(),
        branch: "topic".into(),
        origin: None,
    });
    let client = runtime(cloud)?;
    assert!(add(
        &client,
        ENV,
        &root,
        session,
        PROVIDER,
        ChatChoice::default()
    )
    .is_err());
    assert_eq!(snapshot(&client, ENV.into(), PROVIDER)?.nodes.len(), 0);
    Ok(())
}

#[test]
fn invalid_targets_leave_no_empty_session() -> Result<(), Box<dyn std::error::Error>> {
    let client = runtime(environment())?;
    let root = std::env::temp_dir();
    assert!(create(&client, "unknown", &root, PROVIDER, ChatChoice::default()).is_err());
    assert!(create(
        &client,
        ENV,
        &root.join("other"),
        PROVIDER,
        ChatChoice::default()
    )
    .is_err());
    assert!(create(
        &client,
        ENV,
        &root,
        AgentPreset::Shell,
        ChatChoice::default()
    )
    .is_err());
    let saved = snapshot(&client, ENV.into(), PROVIDER)?;
    assert_eq!(saved.sessions.len(), 0);
    assert_eq!(saved.nodes.len(), 0);
    Ok(())
}

#[test]
fn disconnected_ssh_never_creates_a_session() -> Result<(), Box<dyn std::error::Error>> {
    let mut remote = environment();
    let host = Host::Ssh {
        destination: "example.invalid".parse()?,
    };
    remote.host = host.clone();
    let root = remote.groups[0].root.clone();
    let client = runtime(remote)?;
    let destination = Destination {
        environment: ENV,
        host: &host,
    };
    assert!(create(&client, destination, &root, PROVIDER, ChatChoice::default()).is_err());
    let state = client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(TIMEOUT)?;
    assert_eq!(state.environments[0].sessions.len(), 0);
    assert_eq!(state.environments[0].nodes.len(), 0);
    Ok(())
}

#[test]
fn remote_and_cloud_sessions_are_not_local_targets() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir();
    let mut remote = environment();
    remote.host = Host::Ssh {
        destination: "example.invalid".parse()?,
    };
    assert!(create(
        &runtime(remote)?,
        ENV,
        &root,
        PROVIDER,
        ChatChoice::default()
    )
    .is_err());
    let mut cloud = environment();
    cloud.new_session(Some(cloud.groups[0].id), SessionSpec::default());
    cloud.sessions[0].cloud = Some(CloudPlacement {
        runner: CloudRunnerId(1),
        repo_dir: "repo".into(),
        worktree: "tree".into(),
        branch: "topic".into(),
        origin: None,
    });
    let client = runtime(cloud)?;
    assert!(create(&client, ENV, &root, PROVIDER, ChatChoice::default()).is_err());
    assert_eq!(snapshot(&client, ENV.into(), PROVIDER)?.sessions.len(), 1);
    Ok(())
}
