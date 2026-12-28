pub(crate) mod agent;
pub(crate) mod archive;
#[cfg(test)]
mod tests;
use krad_client::InProcess;
use krad_domain::{
    AgentPreset, AgentState, ChatBookmarks, ChatCheckpoints, ChatChoice, ChatUsage,
    EnvironmentData, EnvironmentEdit, GroupId, NodeEdit, NodeField, NodeKind, NodePlace, ResumeId,
    SessionEdit, SessionId, TerminalId, TerminalNode, TextScale, NEW_CHAT_LABEL,
};
use krad_protocol::{Command, Reply, Scope};
use krad_runtime::runs_in_runtime;
use std::path::{Component, Path};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(10);
const NOT_LOCAL: &str = "Select a local project.";
const CHANGED: &str = "The workspace changed. Refresh it and try again.";
const UNSUPPORTED: &str = "This agent does not support structured chats.";

#[derive(Clone, Copy)]
pub(crate) struct Destination<'a> {
    pub(crate) environment: &'a str,
    pub(crate) host: &'a krad_domain::Host,
}

impl<'a> From<&'a str> for Destination<'a> {
    fn from(environment: &'a str) -> Self {
        Self {
            environment,
            host: &krad_domain::Host::Local,
        }
    }
}

fn snapshot(
    client: &InProcess,
    environment: Destination<'_>,
    harness: AgentPreset,
) -> Result<EnvironmentData, String> {
    let state = client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(TIMEOUT)
        .map_err(|error| error.to_string())?;
    if let AgentPreset::Acp(id) = harness {
        if state.settings.acp.agent(id).is_none() {
            return Err(UNSUPPORTED.to_owned());
        }
    }
    let data = state
        .environments
        .into_iter()
        .find(|env| env.name.as_str() == environment.environment)
        .ok_or(CHANGED)?;
    if &data.host != environment.host {
        return Err(CHANGED.into());
    }
    match &data.host {
        krad_domain::Host::Local => {}
        krad_domain::Host::Ssh { .. }
        | krad_domain::Host::Wsl { .. }
        | krad_domain::Host::Extension { .. }
            if state
                .hosts
                .hosts
                .iter()
                .any(|entry| entry.environment == data.name && entry.state.is_connected()) => {}
        _ => return Err("Connect to the workspace before opening a tab.".into()),
    }
    Ok(data)
}

fn project(data: &EnvironmentData, root: &Path) -> Result<GroupId, String> {
    let mut groups = data.groups.iter().filter(|group| group.root == root);
    let group = groups.next().ok_or(NOT_LOCAL)?.id;
    if groups.next().is_some() || (data.host.is_local() && !root.is_dir()) {
        return Err(NOT_LOCAL.to_owned());
    }
    if data.current_session().is_some_and(|session| {
        session.group == Some(group)
            && (session.cloud.is_some()
                || session.tiles().any(|id| {
                    data.nodes
                        .iter()
                        .any(|node| node.id == id && node.cloud.is_some())
                }))
    }) {
        return Err(NOT_LOCAL.to_owned());
    }
    Ok(group)
}

pub(crate) fn edit(
    client: &InProcess,
    data: &EnvironmentData,
    edit: impl Into<EnvironmentEdit>,
) -> Result<(), String> {
    let command = Command::from((data.name.clone(), edit.into()));
    let handle = client.handle();
    match handle
        .send(handle.next_request(), command)
        .wait_timeout(TIMEOUT)
        .map_err(|_| CHANGED)?
    {
        Reply::Accepted => Ok(()),
        Reply::Refused { message, .. } => Err(message),
    }
}

fn pane_node(
    id: TerminalId,
    group: GroupId,
    harness: Option<AgentPreset>,
    choice: ChatChoice,
    resume: Option<ResumeId>,
) -> TerminalNode {
    let (kind, label) = if harness.is_some() {
        (NodeKind::Chat, NEW_CHAT_LABEL)
    } else {
        (NodeKind::Terminal, "Terminal")
    };
    TerminalNode {
        id,
        title: TerminalNode::first_title(label, id),
        state: AgentState::Idle,
        harness,
        resume,
        group: Some(group),
        text_scale: TextScale::default(),
        kind,
        file: None,
        extension: None,
        bookmarks: ChatBookmarks::default(),
        usage: ChatUsage::default(),
        checkpoints: ChatCheckpoints::default(),
        choice,
        cloud: None,
    }
}

fn local_root(environment: &str, root: &Path) -> Result<(), String> {
    if environment.trim().is_empty()
        || !krad_domain::is_rooted(root)
        || root
            .components()
            .any(|part| matches!(part, Component::ParentDir))
    {
        return Err(NOT_LOCAL.to_owned());
    }
    Ok(())
}

fn checked(environment: &str, root: &Path, harness: AgentPreset) -> Result<(), String> {
    local_root(environment, root)?;
    if !runs_in_runtime(harness) {
        return Err(UNSUPPORTED.to_owned());
    }
    Ok(())
}

fn fresh_ids(data: &EnvironmentData) -> bool {
    !matches!(data.next_id, 0 | u64::MAX)
        && data
            .nodes
            .iter()
            .all(|node| node.id.as_u64() < data.next_id)
        && data
            .sessions
            .iter()
            .all(|session| session.id.as_u64() != u64::MAX)
}

fn local_tiles(
    data: &EnvironmentData,
    session: SessionId,
    group: GroupId,
) -> Result<Vec<TerminalId>, String> {
    let found = data.session(session).ok_or(CHANGED)?;
    let tiles = found.tiles().collect::<Vec<_>>();
    if found.group != Some(group)
        || found.cloud.is_some()
        || data
            .nodes
            .iter()
            .any(|node| tiles.contains(&node.id) && node.cloud.is_some())
    {
        return Err(NOT_LOCAL.to_owned());
    }
    Ok(tiles)
}

pub(crate) fn create<'a>(
    client: &InProcess,
    environment: impl Into<Destination<'a>>,
    root: &Path,
    harness: AgentPreset,
    choice: ChatChoice,
) -> Result<(EnvironmentData, TerminalId), String> {
    named(client, environment, root, harness, choice, String::new())
}

pub(crate) fn check_template(
    client: &InProcess,
    environment: &str,
    root: &Path,
    harness: AgentPreset,
) -> Result<(), String> {
    checked(environment, root, harness)?;
    let data = snapshot(client, environment.into(), harness)?;
    project(&data, root)?;
    if !fresh_ids(&data) {
        return Err(CHANGED.into());
    }
    Ok(())
}

pub(crate) fn named<'a>(
    client: &InProcess,
    environment: impl Into<Destination<'a>>,
    root: &Path,
    harness: AgentPreset,
    choice: ChatChoice,
    name: String,
) -> Result<(EnvironmentData, TerminalId), String> {
    let environment = environment.into();
    checked(environment.environment, root, harness)?;
    first_node(client, environment, root, Some(harness), choice, name, None)
}

pub(crate) fn create_resumed<'a>(
    client: &InProcess,
    environment: impl Into<Destination<'a>>,
    root: &Path,
    harness: AgentPreset,
    choice: ChatChoice,
    resume: ResumeId,
) -> Result<(EnvironmentData, TerminalId), String> {
    let environment = environment.into();
    checked(environment.environment, root, harness)?;
    first_node(
        client,
        environment,
        root,
        Some(harness),
        choice,
        String::new(),
        Some(resume),
    )
}

pub(crate) fn create_terminal(
    client: &InProcess,
    environment: Destination<'_>,
    root: &Path,
) -> Result<(EnvironmentData, TerminalId), String> {
    local_root(environment.environment, root)?;
    first_node(
        client,
        environment,
        root,
        None,
        ChatChoice::default(),
        String::new(),
        None,
    )
}

fn first_node(
    client: &InProcess,
    environment: Destination<'_>,
    root: &Path,
    provider: Option<AgentPreset>,
    choice: ChatChoice,
    name: String,
    resume: Option<ResumeId>,
) -> Result<(EnvironmentData, TerminalId), String> {
    let harness = provider.unwrap_or(AgentPreset::Shell);
    let (opened, group, session, id) = empty_session(client, environment, root, harness, name)?;
    let expected = resume.clone();
    let node = pane_node(id, group, provider, choice, resume);
    let kind = node.kind;
    if let Err(error) = edit(
        client,
        &opened,
        NodeEdit::Open {
            node: Box::new(node),
            place: NodePlace::Tab { anchor: None },
        },
    ) {
        if let Err(cleanup) = close_empty_session(client, environment, harness, &opened, session) {
            return Err(format!("{error} ({cleanup})"));
        }
        return Err(error);
    }
    let confirmed = snapshot(client, environment, harness)?;
    if project(&confirmed, root)? != group
        || confirmed.active_session != Some(session)
        || confirmed.session_of(id) != Some(session)
        || local_tiles(&confirmed, session, group)? != [id]
        || !confirmed.nodes.iter().any(|n| {
            n.id == id
                && n.kind == kind
                && n.harness == provider
                && n.group == Some(group)
                && n.cloud.is_none()
                && n.resume == expected
        })
    {
        return Err(CHANGED.to_owned());
    }
    Ok((confirmed, id))
}

fn close_empty_session(
    client: &InProcess,
    environment: Destination<'_>,
    harness: AgentPreset,
    fallback: &EnvironmentData,
    session: SessionId,
) -> Result<(), String> {
    let current = snapshot(client, environment, harness).unwrap_or_else(|_| fallback.clone());
    let is_empty = current
        .sessions
        .iter()
        .find(|existing| existing.id == session)
        .is_some_and(|existing| existing.tiles().next().is_none());
    if !is_empty {
        return Ok(());
    }
    edit(client, &current, SessionEdit::Close { session })
}

fn empty_session(
    client: &InProcess,
    environment: Destination<'_>,
    root: &Path,
    harness: AgentPreset,
    name: String,
) -> Result<(EnvironmentData, GroupId, SessionId, TerminalId), String> {
    let data = snapshot(client, environment, harness)?;
    let group = project(&data, root)?;
    if harness == AgentPreset::Shell
        && data
            .sessions
            .iter()
            .any(|session| session.group == Some(group))
    {
        return Err(CHANGED.to_owned());
    }
    if !fresh_ids(&data) {
        return Err(CHANGED.to_owned());
    }
    let id = TerminalId(data.next_id);
    let session = data.next_session_id();
    edit(
        client,
        &data,
        SessionEdit::Open {
            session,
            group: Some(group),
            name,
            shown: true,
        },
    )?;
    let opened = snapshot(client, environment, harness)?;
    if project(&opened, root)? != group
        || opened.next_id != data.next_id
        || opened
            .current_session()
            .is_none_or(|s| s.id != session || s.group != Some(group) || s.tiles().next().is_some())
    {
        return Err(CHANGED.to_owned());
    }
    Ok((opened, group, session, id))
}

pub(crate) fn add<'a>(
    client: &InProcess,
    environment: impl Into<Destination<'a>>,
    root: &Path,
    session: SessionId,
    harness: AgentPreset,
    choice: ChatChoice,
) -> Result<(EnvironmentData, TerminalId), String> {
    let environment = environment.into();
    checked(environment.environment, root, harness)?;
    add_node(
        client,
        environment,
        root,
        session,
        Some(harness),
        choice,
        Placement::Tab(None),
    )
}

pub(crate) fn add_terminal<'a>(
    client: &InProcess,
    environment: impl Into<Destination<'a>>,
    root: &Path,
    session: SessionId,
    anchor: Option<TerminalId>,
) -> Result<(EnvironmentData, TerminalId), String> {
    let environment = environment.into();
    local_root(environment.environment, root)?;
    add_node(
        client,
        environment,
        root,
        session,
        None,
        ChatChoice::default(),
        Placement::Tab(anchor),
    )
}

#[derive(Clone, Copy)]
enum Placement<'a> {
    Tab(Option<TerminalId>),
    Wsl(TerminalId),
    Titled(&'a str),
}

pub(crate) fn add_titled(
    client: &InProcess,
    environment: Destination<'_>,
    root: &Path,
    preferred: Option<SessionId>,
    title: &str,
) -> Result<TerminalId, String> {
    local_root(environment.environment, root)?;
    let data = snapshot(client, environment, AgentPreset::Shell)?;
    let group = project(&data, root)?;
    let is_usable = |id: &SessionId| local_tiles(&data, *id, group).is_ok();
    let session = preferred
        .or(data.active_session)
        .filter(is_usable)
        .or_else(|| {
            let sessions = data.sessions_of(Some(group)).map(|session| session.id);
            sessions.filter(is_usable).last()
        });
    let choice = ChatChoice::default();
    let Some(session) = session else {
        let (data, id) = first_node(client, environment, root, None, choice, String::new(), None)?;
        let named = NodeEdit::Set {
            terminal: id,
            field: NodeField::Title(title.to_owned()),
        };
        edit(client, &data, named)?;
        return Ok(id);
    };
    let place = Placement::Titled(title);
    add_node(client, environment, root, session, None, choice, place).map(|(_, id)| id)
}

pub(crate) fn add_wsl(
    client: &InProcess,
    environment: &str,
    root: &Path,
    session: SessionId,
    anchor: TerminalId,
    launch: krad_runtime::TerminalLaunch,
) -> Result<(EnvironmentData, TerminalId), String> {
    local_root(environment, root)?;
    if krad_domain::parse_wsl_path(root).is_some() {
        return Err(NOT_LOCAL.into());
    }
    let (data, id) = add_node(
        client,
        environment.into(),
        root,
        session,
        None,
        ChatChoice::default(),
        Placement::Wsl(anchor),
    )?;
    drop(client.handle().open_terminal(
        krad_protocol::AgentRef {
            environment: data.name.clone(),
            terminal: id,
        },
        launch,
    ));
    Ok((data, id))
}

fn add_node(
    client: &InProcess,
    environment: Destination<'_>,
    root: &Path,
    session: SessionId,
    provider: Option<AgentPreset>,
    choice: ChatChoice,
    placement: Placement<'_>,
) -> Result<(EnvironmentData, TerminalId), String> {
    let anchor = match placement {
        Placement::Tab(anchor) => anchor,
        Placement::Wsl(id) => Some(id),
        Placement::Titled(_) => None,
    };
    let harness = provider.unwrap_or(AgentPreset::Shell);
    let mut data = snapshot(client, environment, harness)?;
    let group = project(&data, root)?;
    let siblings = local_tiles(&data, session, group)?;
    if anchor.is_some_and(|id| !siblings.contains(&id)) {
        return Err(CHANGED.to_owned());
    }
    if provider.is_none()
        && matches!(placement, Placement::Tab(None))
        && data.nodes.iter().any(|node| {
            siblings.contains(&node.id) && node.kind == NodeKind::Terminal && node.harness.is_none()
        })
    {
        return Err(CHANGED.to_owned());
    }
    if data.active_session != Some(session) {
        edit(client, &data, SessionEdit::Select { session })?;
        data = snapshot(client, environment, harness)?;
        if project(&data, root)? != group
            || data.active_session != Some(session)
            || local_tiles(&data, session, group)? != siblings
        {
            return Err(CHANGED.to_owned());
        }
    }
    if !fresh_ids(&data) {
        return Err(CHANGED.to_owned());
    }
    let id = TerminalId(data.next_id);
    let mut node = pane_node(id, group, provider, choice, None);
    match placement {
        Placement::Tab(_) => {}
        Placement::Wsl(_) => node.title = TerminalNode::first_title("WSL", id),
        Placement::Titled(title) => title.clone_into(&mut node.title),
    }
    let kind = node.kind;
    edit(
        client,
        &data,
        NodeEdit::Open {
            node: Box::new(node),
            place: NodePlace::Tab { anchor },
        },
    )?;
    let confirmed = snapshot(client, environment, harness)?;
    let tiles = local_tiles(&confirmed, session, group)?;
    if project(&confirmed, root)? != group
        || confirmed.active_session != Some(session)
        || confirmed.session_of(id) != Some(session)
        || confirmed.sessions.len() != data.sessions.len()
        || tiles.iter().filter(|tile| **tile != id).ne(siblings.iter())
        || anchor.is_some_and(|prior| !tiles.windows(2).any(|pair| pair == [prior, id]))
        || !confirmed.nodes.iter().any(|n| {
            n.id == id
                && n.kind == kind
                && n.harness == provider
                && n.group == Some(group)
                && n.cloud.is_none()
        })
    {
        return Err(CHANGED.to_owned());
    }
    Ok((confirmed, id))
}
