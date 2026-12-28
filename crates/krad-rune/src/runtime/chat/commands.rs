use std::time::Duration;

use krad_client::{InProcess, RuntimeClient};
use krad_domain::{
    new_session_id, AcpWanted, AgentPreset, ChatChoice, EnvironmentData, LiveSession, NodeEdit,
    NodeField, NodeKind, Prompt, TerminalId, TerminalNode, DEFAULT_CHAT_HARNESS,
};
use krad_protocol::{AgentRef, ChatCommand, ChatOpen, Command, Reply, Scope};
use krad_runtime::{runs_in_runtime, WaitError};

const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
const LOCAL_ONLY: &str = "This chat belongs to another machine.";
const MISSING: &str = "This chat is no longer available.";
const CHANGED: &str = "The chat changed. Refresh the workspace before continuing.";
const UNSUPPORTED: &str = "This agent does not support structured chats.";
const EMPTY_PROMPT: &str = "Enter a message before sending.";
const UNKNOWN_DELIVERY: &str =
    "The runtime did not confirm delivery. Check the conversation before retrying.";

fn placement(env: &EnvironmentData, id: TerminalId) -> Option<&krad_domain::CloudPlacement> {
    env.session_of(id)
        .and_then(|key| env.session(key))?
        .cloud
        .as_ref()
}

#[cfg(test)]
fn local_node(env: &EnvironmentData, id: TerminalId) -> Result<&TerminalNode, String> {
    if !env.host.is_local() || placement(env, id).is_some() {
        return Err(LOCAL_ONLY.into());
    }
    runtime_node(env, id)
}

fn runtime_node(env: &EnvironmentData, id: TerminalId) -> Result<&TerminalNode, String> {
    let node = env
        .nodes
        .iter()
        .find(|node| node.id == id && node.kind == NodeKind::Chat)
        .ok_or(MISSING)?;
    match &env.host {
        krad_domain::Host::Local if node.cloud.is_none() || placement(env, id).is_some() => {}
        krad_domain::Host::Ssh { .. }
        | krad_domain::Host::Wsl { .. }
        | krad_domain::Host::Extension { .. }
            if node.cloud.is_none() && placement(env, id).is_none() => {}
        _ => return Err(LOCAL_ONLY.into()),
    }
    if !runs_in_runtime(harness(node)) {
        return Err(UNSUPPORTED.into());
    }
    Ok(node)
}

fn harness(node: &TerminalNode) -> AgentPreset {
    node.harness.unwrap_or(DEFAULT_CHAT_HARNESS)
}

fn current_node<'a>(
    env: &EnvironmentData,
    current: &'a EnvironmentData,
    id: TerminalId,
) -> Result<&'a TerminalNode, String> {
    if env.host != current.host || placement(env, id) != placement(current, id) {
        return Err(LOCAL_ONLY.into());
    }
    let selected = runtime_node(env, id)?;
    let node = runtime_node(current, id)?;
    if env.name != current.name
        || harness(selected) != harness(node)
        || env.session_of(id) != current.session_of(id)
        || selected.group != node.group
        || env.group_of(id).map(|g| &g.root) != current.group_of(id).map(|g| &g.root)
        || (selected.resume.is_some() && selected.resume != node.resume)
    {
        return Err(CHANGED.into());
    }
    Ok(node)
}

fn opening(
    node: &TerminalNode,
    defaults: Option<&ChatChoice>,
    conversation: Conversation<'_>,
) -> ChatOpen {
    let choice = match (conversation, defaults) {
        (Conversation::Existing, Some(remembered)) => node.choice.clone().or(remembered),
        (Conversation::New | Conversation::Fork(_), Some(remembered)) => ChatChoice {
            effort: node.choice.effort.or(remembered.effort),
            ..node.choice.clone()
        },
        (_, None) => node.choice.clone(),
    };
    ChatOpen {
        harness: harness(node),
        model: choice.model,
        effort: choice.effort,
        permission_mode: choice.mode,
        mcp_servers: None,
        acp: AcpWanted {
            mode: choice.agent_mode,
            effort: choice.effort,
            ..AcpWanted::default()
        },
        session: match (conversation, &node.resume) {
            (Conversation::Fork(from), _) => LiveSession::Fork(from.clone()),
            (_, Some(resume)) => LiveSession::Resume(resume.clone()),
            (_, None) => LiveSession::Start(new_session_id()),
        },
        messages: Vec::new(),
        notices: Vec::new(),
    }
}

pub(crate) fn handoff(
    client: &InProcess,
    environments: &mut [EnvironmentData],
    change: krad_runtime::ChatHandoff,
) -> Result<(), String> {
    let env = environments
        .iter_mut()
        .find(|e| e.name == change.chat.environment)
        .ok_or(MISSING)?;
    let id = change.chat.terminal;
    if harness(runtime_node(env, id)?) != change.source || placement(env, id).is_some() {
        return Err(CHANGED.into());
    }
    let target = change.target;
    let choice = change.choice.clone();
    match client.handle().handoff(change).wait_timeout(REPLY_TIMEOUT) {
        Ok(Reply::Accepted) => {
            let node = env
                .nodes
                .iter_mut()
                .find(|node| node.id == id)
                .ok_or(MISSING)?;
            node.harness = Some(target);
            node.choice = choice;
            node.resume = None;
            Ok(())
        }
        Ok(Reply::Refused { message, .. }) => Err(message),
        Err(WaitError::TimedOut) => Err(UNKNOWN_DELIVERY.into()),
        Err(error) => Err(error.to_string()),
    }
}

fn chosen(current: &ChatChoice, command: &ChatCommand) -> Option<ChatChoice> {
    let mut choice = current.clone();
    match command {
        ChatCommand::SetModel { model, .. } => choice.model = Some(model.clone()),
        ChatCommand::SetEffort { effort, .. } => choice.effort = *effort,
        ChatCommand::SetPermissionMode { mode, .. } => {
            choice.mode = Some(*mode);
            choice.agent_mode = None;
        }
        ChatCommand::SetAcpMode { mode, .. } => {
            choice.mode = mode.permission();
            choice.agent_mode = Some(mode.clone());
        }
        _ => return None,
    }
    Some(choice)
}

pub(crate) fn configure(
    client: &InProcess,
    environments: &mut [EnvironmentData],
    command: ChatCommand,
) -> Result<(), String> {
    let Some(chat) = command.chat() else {
        return submit(client, command);
    };
    let env = environments
        .iter_mut()
        .find(|env| env.name == chat.environment)
        .ok_or(MISSING)?;
    let terminal = chat.terminal;
    let node = runtime_node(env, terminal)?;
    let Some(choice) = chosen(&node.choice, &command) else {
        return submit(client, command);
    };
    submit(client, command)?;
    if node.choice == choice {
        return Ok(());
    }
    let edit = NodeEdit::Set {
        terminal,
        field: NodeField::Choice(choice.clone()),
    };
    crate::runtime::mutations::edit(client, env, edit)
        .map_err(|error| format!("Chat updated but the choice could not be saved: {error}"))?;
    let node = env
        .nodes
        .iter_mut()
        .find(|node| node.id == terminal)
        .ok_or(MISSING)?;
    node.choice = choice;
    Ok(())
}

pub(crate) fn submit(client: &InProcess, command: ChatCommand) -> Result<(), String> {
    let result = client
        .handle()
        .send(client.next_request(), Command::Chat(command))
        .wait_timeout(REPLY_TIMEOUT);
    match result {
        Ok(Reply::Accepted) => Ok(()),
        Ok(Reply::Refused { message, .. }) => Err(message),
        Err(WaitError::TimedOut) => Err(UNKNOWN_DELIVERY.into()),
        Err(error) => Err(error.to_string()),
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Conversation<'a> {
    New,
    Existing,
    Fork(&'a krad_domain::ResumeId),
}

fn ensure_open(
    client: &InProcess,
    env: &EnvironmentData,
    id: TerminalId,
    conversation: Conversation<'_>,
) -> Result<AgentRef, String> {
    open_with_servers(client, env, id, conversation, None)
}

fn open_with_servers(
    client: &InProcess,
    env: &EnvironmentData,
    id: TerminalId,
    conversation: Conversation<'_>,
    servers: Option<Vec<krad_domain::McpServerName>>,
) -> Result<AgentRef, String> {
    let snapshot = client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(REPLY_TIMEOUT)
        .map_err(|error| error.to_string())?;
    let current = snapshot
        .environments
        .iter()
        .find(|data| data.name == env.name)
        .ok_or(MISSING)?;
    let node = current_node(env, current, id)?;
    if !current.host.is_local()
        && !snapshot
            .hosts
            .hosts
            .iter()
            .any(|h| h.environment == current.name && h.state.is_connected())
    {
        return Err("Connect to the SSH workspace before opening this chat.".into());
    }
    let chat = AgentRef {
        environment: current.name.clone(),
        terminal: id,
    };
    if let Some(summary) = snapshot
        .chats
        .iter()
        .find(|summary| summary.tail.chat == chat)
    {
        if summary.state.harness != harness(node) {
            return Err(CHANGED.into());
        }
        return Ok(chat);
    }
    let defaults = snapshot.settings.chat_defaults.get(&harness(node));
    let mut start = opening(node, defaults, conversation);
    start.mcp_servers = servers;
    submit(
        client,
        ChatCommand::Open {
            chat: chat.clone(),
            start: Box::new(start),
        },
    )?;
    Ok(chat)
}

pub(crate) fn open(
    client: &InProcess,
    env: &EnvironmentData,
    id: TerminalId,
) -> Result<(), String> {
    ensure_open(client, env, id, Conversation::Existing).map(drop)
}

pub(crate) fn fork(
    client: &InProcess,
    env: &EnvironmentData,
    id: TerminalId,
    from: &krad_domain::ResumeId,
) -> Result<(), String> {
    ensure_open(client, env, id, Conversation::Fork(from)).map(drop)
}

fn message(text: &str) -> Result<Prompt, String> {
    let prompt = Prompt::new(text, Vec::new());
    if prompt.is_empty() {
        return Err(EMPTY_PROMPT.into());
    }
    Ok(prompt)
}

pub(crate) fn start_template(
    client: &InProcess,
    env: &EnvironmentData,
    id: TerminalId,
    template: &krad_domain::TemplateLaunch,
) -> Result<(), String> {
    let chat = open_with_servers(
        client,
        env,
        id,
        Conversation::New,
        template.mcp_servers.clone(),
    )?;
    if let Some(text) = &template.prompt {
        submit(
            client,
            ChatCommand::Send {
                chat,
                prompt: message(text)?,
            },
        )?;
    }
    Ok(())
}

pub(crate) fn send(
    client: &InProcess,
    env: &EnvironmentData,
    id: TerminalId,
    text: &str,
    conversation: Conversation<'_>,
) -> Result<(), String> {
    let prompt = message(text)?;
    let chat = ensure_open(client, env, id, conversation)?;
    submit(client, ChatCommand::Send { chat, prompt })
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{
        CloudPlacement, CloudRunnerId, Effort, EnvironmentName, Host, ModelId, PermissionMode,
    };

    const CHAT: TerminalId = TerminalId(1);
    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn environment() -> serde_json::Result<EnvironmentData> {
        let mut env = EnvironmentData::empty(EnvironmentName::new("workspace".into()));
        env.nodes.push(serde_json::from_str(r#"{"id":1,"title":"Project","kind":"Chat","state":"Idle","harness":"Codex","resume":"chat-1"}"#)?);
        env.enter_sessions();
        Ok(env)
    }

    #[test]
    fn sibling_inherits_the_model_without_copying_automatic_permissions() -> TestResult {
        let mut env = environment()?;
        let model = ModelId::parse("selected").ok_or("invalid model")?;
        env.nodes[0].choice.model = Some(model.clone());
        env.nodes[0].choice.mode = Some(PermissionMode::Auto);
        let source = runtime_node(&env, CHAT)?;
        let mut draft = crate::features::chat::start::Model::default();
        draft.follow_chat(harness(source), source.choice.model.clone());
        assert_eq!(draft.harness, AgentPreset::Codex);
        assert_eq!(draft.chat_choice(&[]).model, Some(model));
        assert_eq!(draft.chat_choice(&[]).mode, Some(PermissionMode::Manual));
        assert!(runtime_node(&env, TerminalId(99)).is_err());
        Ok(())
    }

    #[test]
    fn the_mode_of_an_agent_is_saved_and_reopened_until_a_permission_replaces_it() -> TestResult {
        let chat = AgentRef {
            environment: EnvironmentName::new("workspace".into()),
            terminal: CHAT,
        };
        let plan = krad_domain::AcpModeId("plan".to_owned());
        let picked = ChatCommand::SetAcpMode {
            chat: chat.clone(),
            mode: plan.clone(),
        };
        let saved = chosen(&ChatChoice::default(), &picked).ok_or("nothing was chosen")?;
        assert_eq!(saved.mode, Some(PermissionMode::Plan));
        let mut env = environment()?;
        env.nodes[0].choice = saved.clone();
        let defaults = ChatChoice {
            mode: Some(PermissionMode::Manual),
            ..ChatChoice::default()
        };
        let start = opening(&env.nodes[0], Some(&defaults), Conversation::Existing);
        assert_eq!(start.acp.mode, Some(plan));
        let permission = ChatCommand::SetPermissionMode {
            chat,
            mode: PermissionMode::Auto,
        };
        let replaced = chosen(&saved, &permission).ok_or("nothing was chosen")?;
        assert_eq!(replaced.mode, Some(PermissionMode::Auto));
        assert_eq!(replaced.agent_mode, None);
        Ok(())
    }

    #[test]
    fn opening_restores_the_saved_conversation_without_granting_trust() -> TestResult {
        let mut env = environment()?;
        env.nodes[0].choice.mode = Some(PermissionMode::Plan);
        let saved = local_node(&env, CHAT)?;
        let defaults = ChatChoice {
            model: ModelId::parse("test-model"),
            effort: Some(Effort::High),
            mode: Some(PermissionMode::Manual),
            agent_mode: None,
        };
        let start = opening(saved, Some(&defaults), Conversation::Existing);
        assert_eq!(start.harness, AgentPreset::Codex);
        assert_eq!(start.session.history(), saved.resume.as_ref());
        assert_eq!(start.model, defaults.model);
        assert_eq!(start.effort, defaults.effort);
        assert_eq!(start.acp.effort, defaults.effort);
        assert_eq!(start.permission_mode, Some(PermissionMode::Plan));
        assert_eq!(start.mcp_servers, None);
        env.nodes[0].resume = None;
        assert!(matches!(
            opening(&env.nodes[0], None, Conversation::New).session,
            LiveSession::Start(_)
        ));
        Ok(())
    }

    #[test]
    fn new_chat_default_does_not_restore_an_unselected_model_or_permissions() -> TestResult {
        let env = environment()?;
        let defaults = ChatChoice {
            model: ModelId::parse("previous"),
            effort: Some(Effort::High),
            mode: Some(PermissionMode::Plan),
            ..ChatChoice::default()
        };
        let start = opening(&env.nodes[0], Some(&defaults), Conversation::New);
        assert_eq!(start.model, None);
        assert_eq!(start.permission_mode, None);
        assert_eq!(start.effort, defaults.effort);
        Ok(())
    }

    #[test]
    fn ssh_chat_inherits_the_provider_but_waits_for_the_matching_host() -> TestResult {
        let mut saved = environment()?;
        saved.host = Host::Ssh {
            destination: "example.invalid".parse()?,
        };
        assert_eq!(current_node(&saved, &saved, CHAT)?.id, CHAT);
        assert_eq!(harness(runtime_node(&saved, CHAT)?), AgentPreset::Codex);
        let mut other = saved.clone();
        other.host = Host::Ssh {
            destination: "another.invalid".parse()?,
        };
        assert_eq!(current_node(&saved, &other, CHAT), Err(LOCAL_ONLY.into()));
        let mut setup = krad_runtime::RuntimeSetup::default();
        setup.environments.state.environments.push(saved.clone());
        let client = InProcess::new(krad_runtime::Runtime::start(setup)?);
        assert!(open(&client, &saved, CHAT).is_err());
        assert!(send(&client, &saved, CHAT, "test", Conversation::Existing).is_err());
        let snapshot = client
            .handle()
            .snapshot(Scope::Runtime)
            .wait_timeout(REPLY_TIMEOUT)?;
        assert_eq!(snapshot.chats.len(), 0);
        assert!(snapshot
            .hosts
            .hosts
            .iter()
            .all(|h| h.state.connects_when_shown()));
        Ok(())
    }

    #[test]
    fn stale_remote_cloud_and_non_chat_targets_are_refused() -> TestResult {
        let saved = environment()?;
        let mut live = saved.clone();
        live.host = Host::Ssh {
            destination: "build-server".parse()?,
        };
        assert_eq!(current_node(&saved, &live, CHAT), Err(LOCAL_ONLY.into()));
        live.host = Host::Local;
        live.sessions[0].cloud = Some(CloudPlacement {
            runner: CloudRunnerId(1),
            repo_dir: "repo".into(),
            worktree: "tree".into(),
            branch: "topic".into(),
            origin: None,
        });
        assert_eq!(current_node(&saved, &live, CHAT), Err(LOCAL_ONLY.into()));
        assert!(current_node(&live, &live, CHAT).is_ok());
        assert_eq!(local_node(&live, CHAT), Err(LOCAL_ONLY.into()));
        let mut other = live.clone();
        other.sessions[0]
            .cloud
            .as_mut()
            .ok_or("missing placement")?
            .branch
            .push_str("-new");
        assert_eq!(current_node(&other, &live, CHAT), Err(LOCAL_ONLY.into()));
        live.sessions[0].cloud = None;
        live.nodes[0].resume = Some(new_session_id());
        assert_eq!(current_node(&saved, &live, CHAT), Err(CHANGED.into()));
        live.nodes[0].harness = Some(AgentPreset::Shell);
        assert_eq!(local_node(&live, CHAT), Err(UNSUPPORTED.into()));
        live.nodes[0].kind = NodeKind::Terminal;
        assert_eq!(local_node(&live, CHAT), Err(MISSING.into()));
        Ok(())
    }

    #[test]
    fn blank_message_is_rejected_before_opening_a_chat() {
        assert_eq!(message(" \n "), Err(EMPTY_PROMPT.into()));
        assert_eq!(
            message("  hello\nworld  "),
            Ok(Prompt::from("hello\nworld"))
        );
    }
}
