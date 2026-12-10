use super::worker::{
    chat_permission_mode, led_runtime, main_environment, open_lead_chat, retire_and_reopen,
    spawned, Folder,
};
use super::{answered, call_from, TestResult, ENVIRONMENT, LEAD};
use futures::executor::block_on;
use krad_agents::{Request, Response};
use krad_chat::new_session_id;
use krad_domain::{
    AgentPreset, ChatChoice, EnvironmentEdit, EnvironmentName, ModelId, NodeEdit, NodeField,
    PermissionMode, TerminalId,
};
use krad_protocol::{AgentRef, ChatCommand, Command, Reply, Scope};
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
        agent: AgentPreset::ClaudeCode,
        worktree: None,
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
