use super::worker::{
    chat_permission_mode, fake_harnesses, lead_environment, led_runtime, main_environment,
    open_lead_chat, retire_and_reopen, spawned, start, start_with, Folder,
};
use super::{answered, call_from, TestResult, ENVIRONMENT, LEAD};
use futures::executor::block_on;
use krad_agents::{ErrorCode, Request, Response};
use krad_chat::new_session_id;
use krad_domain::{
    AgentPreset, ChatChoice, EnvironmentEdit, EnvironmentName, Host, LeadOrigin, ModelId,
    ModelOffer, NodeEdit, NodeField, PermissionMode, TerminalId,
};
use krad_protocol::{AgentRef, ChatCommand, Command, ModelsCommand, Reply, Scope};
use krad_runtime::RuntimeHandle;
use std::error::Error;

fn choose_mode(runtime: &RuntimeHandle, chat: &AgentRef, mode: PermissionMode) -> TestResult {
    let set = Command::Chat(ChatCommand::SetPermissionMode {
        chat: chat.clone(),
        mode,
    });
    assert_eq!(
        block_on(runtime.send(runtime.next_request(), set))?,
        Reply::Accepted
    );
    let remembered: Command = (
        chat.environment.clone(),
        EnvironmentEdit::from(NodeEdit::Set {
            terminal: chat.terminal,
            field: NodeField::Choice(ChatChoice {
                mode: Some(mode),
                ..ChatChoice::default()
            }),
        }),
    )
        .into();
    block_on(runtime.send(runtime.next_request(), remembered))?;
    Ok(())
}

fn worker_chat(worker: TerminalId) -> AgentRef {
    AgentRef {
        environment: EnvironmentName::new(ENVIRONMENT.to_owned()),
        terminal: worker,
    }
}

#[test]
fn a_reopened_worker_keeps_the_mode_chosen_for_it_over_its_leads() -> TestResult {
    let folder =
        Folder(std::env::temp_dir().join(format!("krad-lead-{}", new_session_id().as_str())));
    std::fs::create_dir_all(&folder.0)?;
    let runtime = led_runtime(&folder)?;
    open_lead_chat(&runtime, PermissionMode::AcceptEdits)?;
    let worker = spawned(&runtime)?;
    let chat = worker_chat(worker);
    assert_eq!(
        chat_permission_mode(&runtime, &chat)?,
        Some(PermissionMode::AcceptEdits)
    );
    choose_mode(&runtime, &chat, PermissionMode::Auto)?;
    retire_and_reopen(&runtime, worker)?;
    assert_eq!(
        chat_permission_mode(&runtime, &chat)?,
        Some(PermissionMode::Auto)
    );
    let reopened = main_environment(&runtime)?;
    let node = reopened
        .nodes
        .iter()
        .find(|node| node.id == worker)
        .ok_or("the reopened worker has no node")?;
    assert_eq!(node.choice.mode, Some(PermissionMode::Auto));
    Ok(())
}

fn chosen_model(
    runtime: &RuntimeHandle,
    chat: &AgentRef,
) -> Result<Option<ModelId>, Box<dyn Error>> {
    Ok(block_on(runtime.snapshot(Scope::Runtime))?
        .chats
        .into_iter()
        .find(|summary| summary.tail.chat == *chat)
        .and_then(|summary| summary.state.chosen_model))
}

#[test]
fn a_lead_starts_a_worker_on_the_model_it_names() -> TestResult {
    let folder =
        Folder(std::env::temp_dir().join(format!("krad-lead-{}", new_session_id().as_str())));
    std::fs::create_dir_all(&folder.0)?;
    let runtime = led_runtime(&folder)?;
    let opus = ModelId::parse("opus").ok_or("the model name is valid")?;
    let spawn = Request::Spawn {
        agent: Some(AgentPreset::ClaudeCode),
        worktree: None,
        title: None,
        task: "Find why the rotation races".to_owned(),
        model: Some(opus.clone()),
    };
    let worker = match answered(call_from(&runtime, LEAD, spawn)?)? {
        Response::Spawned { terminal } => TerminalId(terminal),
        other => return Err(format!("the lead's worker did not start: {other:?}").into()),
    };
    assert_eq!(
        chosen_model(&runtime, &worker_chat(worker))?,
        Some(opus.clone())
    );
    let started = main_environment(&runtime)?;
    let node = started
        .nodes
        .iter()
        .find(|node| node.id == worker)
        .ok_or("the worker has no node")?;
    assert_eq!(node.choice.model, Some(opus));
    Ok(())
}

#[test]
fn a_chat_that_spawns_owns_its_workers_and_a_refused_spawn_changes_nothing() -> TestResult {
    let folder =
        Folder(std::env::temp_dir().join(format!("krad-lead-{}", new_session_id().as_str())));
    std::fs::create_dir_all(&folder.0)?;
    let mut environment = lead_environment(&folder.0)?;
    environment.nodes[0].harness = Some(AgentPreset::ClaudeCode);
    let runtime = start(environment)?;
    let spawn = |agent| Request::Spawn {
        agent: Some(agent),
        worktree: None,
        title: None,
        task: "Find why the rotation races".to_owned(),
        model: None,
    };
    let unknown = AgentPreset::Acp("nobody".parse()?);
    let refused = answered(call_from(&runtime, LEAD, spawn(unknown))?)?;
    assert!(matches!(refused, Response::Error(_)), "{refused:?}");
    let lead_of = |data: &krad_domain::EnvironmentData| {
        data.session_of(LEAD)
            .and_then(|session| data.session(session))
            .and_then(|session| session.lead.clone())
    };
    assert_eq!(lead_of(&main_environment(&runtime)?), None);
    let worker = match answered(call_from(&runtime, LEAD, spawn(AgentPreset::ClaudeCode))?)? {
        Response::Spawned { terminal } => TerminalId(terminal),
        other => return Err(format!("the chat's worker did not start: {other:?}").into()),
    };
    let lead = lead_of(&main_environment(&runtime)?).ok_or("the chat leads its session")?;
    assert_eq!(lead.origin, LeadOrigin::Spawned);
    assert_eq!(lead.terminal, Some(LEAD));
    assert!(lead.workers.iter().any(|owned| owned.terminal == worker));
    Ok(())
}

#[test]
fn a_subagent_without_a_harness_runs_on_the_one_that_offers_its_model() -> TestResult {
    let folder =
        Folder(std::env::temp_dir().join(format!("krad-lead-{}", new_session_id().as_str())));
    std::fs::create_dir_all(&folder.0)?;
    let mut environment = lead_environment(&folder.0)?;
    environment.nodes[0].harness = Some(AgentPreset::ClaudeCode);
    let runtime = start(environment)?;
    let offer = |value: &str, name: &str| ModelOffer {
        value: value.to_owned(),
        name: name.to_owned(),
        ..ModelOffer::default()
    };
    for (harness, models) in [
        (AgentPreset::ClaudeCode, vec![offer("opus", "Opus 5.6")]),
        (AgentPreset::Codex, vec![offer("gpt-6-luna", "GPT-6 Luna")]),
        (
            AgentPreset::Antigravity.as_subagent(),
            vec![offer("neon-1", "Gemini Neon")],
        ),
        (
            AgentPreset::CommandCode.as_subagent(),
            vec![offer("cc-1", "Command One")],
        ),
    ] {
        let keep = Command::Models(ModelsCommand::Keep {
            host: Host::Local,
            harness,
            models,
        });
        block_on(runtime.send(runtime.next_request(), keep))?;
    }
    let spawn = |model: Option<&str>| Request::Spawn {
        agent: None,
        worktree: None,
        title: Some("List the crates".to_owned()),
        task: "In the workspace, list every crate and report their names".to_owned(),
        model: model.and_then(ModelId::spoken),
    };
    for (model, harness, chosen) in [
        (
            Some("gpt 6 luna"),
            AgentPreset::Codex,
            ModelId::parse("gpt-6-luna"),
        ),
        (None, AgentPreset::ClaudeCode, None),
    ] {
        let worker = match answered(call_from(&runtime, LEAD, spawn(model))?)? {
            Response::Spawned { terminal } => TerminalId(terminal),
            other => return Err(format!("the subagent did not start: {other:?}").into()),
        };
        let data = main_environment(&runtime)?;
        let node = data
            .nodes
            .iter()
            .find(|node| node.id == worker)
            .ok_or("the subagent has no node")?;
        assert_eq!(node.harness, Some(harness));
        assert_eq!(node.choice.model, chosen);
        let session = data
            .session_of(worker)
            .and_then(|session| data.session(session))
            .ok_or("the subagent has no session")?;
        assert_eq!(session.name, "List the crates");
    }
    let refused = answered(call_from(&runtime, LEAD, spawn(Some("mistral")))?)?;
    assert!(matches!(refused, Response::Error(_)), "{refused:?}");
    Ok(())
}

#[test]
fn a_subagent_whose_harness_is_not_installed_is_refused_at_once_and_leaves_nothing_open(
) -> TestResult {
    let folder =
        Folder(std::env::temp_dir().join(format!("krad-lead-{}", new_session_id().as_str())));
    std::fs::create_dir_all(&folder.0)?;
    let mut environment = lead_environment(&folder.0)?;
    environment.nodes[0].harness = Some(AgentPreset::ClaudeCode);
    let mut settings = fake_harnesses()?;
    let missing = folder.0.join("codex").to_string_lossy().into_owned();
    settings
        .harness_commands
        .insert(AgentPreset::Codex, missing);
    let runtime = start_with(vec![environment], settings)?;
    let spawn = Request::Spawn {
        agent: Some(AgentPreset::Codex),
        worktree: None,
        title: None,
        task: "Find why the rotation races".to_owned(),
        model: None,
    };
    let refused = answered(call_from(&runtime, LEAD, spawn)?)?;
    assert!(
        matches!(&refused, Response::Error(error) if error.code == ErrorCode::Failed
            && error.message.contains(AgentPreset::Codex.display_name())),
        "{refused:?}"
    );
    let left = main_environment(&runtime)?;
    assert!(left.nodes.iter().all(|node| node.id == LEAD));
    assert_eq!(left.sessions.len(), 1);
    Ok(())
}
