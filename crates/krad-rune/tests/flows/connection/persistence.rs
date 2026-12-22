mod resume;
mod workers;

use super::*;
use krad_domain::{AgentPreset, ChatChoice, EnvironmentData, EnvironmentName};
use krad_protocol::{Command, EnvironmentCommand, Reply};
use krad_store::LayoutFile;

#[test]
fn explicit_project_and_chat_creation_survive_restart() -> Result<(), Box<dyn std::error::Error>> {
    let dir = TestProfile::create()?;
    let conn = connect_in(&dir.0)?.ok_or("busy")?;
    let handle = conn.client.handle();
    handle.settle().wait_timeout(SETTLE_TIMEOUT)?;
    assert!(!LayoutFile::State.path_in(&dir.0).exists());
    let mut env = EnvironmentData::empty(EnvironmentName::new("workspace".into()));
    env.add_group(dir.0.clone(), None);
    let command = Command::Environments(EnvironmentCommand::Open {
        environment: Box::new(env),
    });
    assert_eq!(
        handle
            .send(handle.next_request(), command)
            .wait_timeout(SETTLE_TIMEOUT)?,
        Reply::Accepted
    );
    let (created, id) = crate::runtime::mutations::create(
        &conn.client,
        "workspace",
        &dir.0,
        AgentPreset::ClaudeCode,
        ChatChoice::default(),
    )?;
    let session = created.active_session.ok_or("missing session")?;
    let (_, shell) = crate::runtime::mutations::add_terminal(
        &conn.client,
        "workspace",
        &dir.0,
        session,
        Some(id),
    )?;
    let (created, middle) = crate::runtime::mutations::add_terminal(
        &conn.client,
        "workspace",
        &dir.0,
        session,
        Some(id),
    )?;
    let scale = krad_domain::TextScale::default().bigger();
    crate::runtime::mutations::edit(
        &conn.client,
        &created,
        krad_domain::NodeEdit::Set {
            terminal: id,
            field: krad_domain::NodeField::TextScale(scale),
        },
    )?;
    drop(conn);
    dir.wait_for_shutdown()?;
    let (layout, file) = crate::runtime::profile::read_layout(&dir.0)?;
    assert!(file.is_some());
    let env = layout
        .state
        .environments
        .first()
        .ok_or("missing workspace")?;
    assert_eq!(env.groups[0].root, dir.0);
    assert!(env
        .session(session)
        .ok_or("lost session")?
        .tiles()
        .eq([id, middle, shell]));
    let restored = crate::runtime::profile::Environment::from(env.clone());
    assert_eq!(restored.groups[0].sessions[0].panes[0].text_scale, scale);
    Ok(())
}

#[test]
fn editing_a_legacy_layout_never_shadows_it() -> Result<(), Box<dyn std::error::Error>> {
    let dir = TestProfile::create()?;
    let path = dir.0.join("layout.json");
    let bytes = br#"{"version":12,"active":"old","environments":[]}"#;
    fs::write(&path, bytes)?;
    let conn = connect_in(&dir.0)?.ok_or("busy")?;
    let handle = conn.client.handle();
    let env = EnvironmentData::empty(EnvironmentName::new("new".into()));
    let command = Command::Environments(EnvironmentCommand::Open {
        environment: Box::new(env),
    });
    assert_eq!(
        handle
            .send(handle.next_request(), command)
            .wait_timeout(SETTLE_TIMEOUT)?,
        Reply::Accepted
    );
    drop(conn);
    dir.wait_for_shutdown()?;
    assert_eq!(fs::read(path)?, bytes);
    assert!(!LayoutFile::State.path_in(&dir.0).exists());
    Ok(())
}

#[test]
fn desktop_layout_reader_recovers_both_chat_tabs_and_their_model_choices(
) -> Result<(), Box<dyn std::error::Error>> {
    use krad_domain::{ModelId, PermissionMode, RuntimeState};
    use krad_store::{open_layout_in, LayoutOpening};

    let dir = TestProfile::create()?;
    let project = dir.0.join("project");
    fs::create_dir(&project)?;
    let note = project.join("overview.md");
    let text = b"# Existing note\r\n";
    fs::write(&note, text)?;
    let mut env = EnvironmentData::empty(EnvironmentName::new("workspace".into()));
    env.add_group(project.clone(), None);
    let mut state = RuntimeState::default();
    state.environments.push(env);
    fs::write(
        LayoutFile::State.path_in(&dir.0),
        serde_json::to_vec(&state)?,
    )?;
    let view = LayoutFile::View.path_in(&dir.0);
    let bytes = br#"{"active":"workspace","sidebar_width":280,"unknown_view_field":123}"#;
    fs::write(&view, bytes)?;
    let before = open_layout_in(&dir.0);
    assert!(matches!(before.opening, LayoutOpening::Read));
    assert_eq!(
        before
            .layout
            .view
            .active
            .as_ref()
            .map(EnvironmentName::as_str),
        Some("workspace")
    );
    let connection = connect_in(&dir.0)?.ok_or("busy")?;
    let choice = |name| ChatChoice {
        model: ModelId::parse(name),
        mode: Some(PermissionMode::Manual),
        ..ChatChoice::default()
    };
    let (created, first) = crate::runtime::mutations::create(
        &connection.client,
        "workspace",
        &project,
        AgentPreset::ClaudeCode,
        choice("opus"),
    )?;
    let session = created.session_of(first).ok_or("session missing")?;
    let (_, second) = crate::runtime::mutations::add(
        &connection.client,
        "workspace",
        &project,
        session,
        AgentPreset::Codex,
        choice("second-model"),
    )?;
    drop(connection);
    dir.wait_for_shutdown()?;
    let reopened = open_layout_in(&dir.0);
    assert!(matches!(reopened.opening, LayoutOpening::Read));
    let workspace = &reopened.layout.state.environments[0];
    assert_eq!(workspace.sessions.len(), 1);
    for (id, model) in [(first, "opus"), (second, "second-model")] {
        assert_eq!(workspace.session_of(id), Some(session));
        let chat = workspace
            .nodes
            .iter()
            .find(|node| node.id == id)
            .ok_or("tab missing")?;
        assert_eq!(chat.choice, choice(model));
    }
    assert_eq!(fs::read(view)?, bytes);
    assert_eq!(fs::read(note)?, text);
    Ok(())
}

fn saved_chat() -> Result<krad_domain::ArchivedChat, &'static str> {
    use krad_domain::{ArchivedChat, TerminalId};
    Ok(ArchivedChat {
        terminal: TerminalId(12),
        title: "Tracing".into(),
        harness: AgentPreset::ClaudeCode,
        resume: "saved-run".parse().map_err(|_| "invalid saved id")?,
        choice: ChatChoice {
            model: krad_domain::ModelId::parse("saved-model"),
            ..ChatChoice::default()
        },
        bookmarks: krad_domain::ChatBookmarks::default(),
        checkpoints: krad_domain::ChatCheckpoints::default(),
    })
}

#[test]
fn archived_chat_keeps_resume_and_choice_across_restart() -> Result<(), Box<dyn std::error::Error>>
{
    use crate::runtime::mutations::archive::{Selection, Target};
    use krad_domain::{ChatHome, LooseChat, RuntimeState};
    let dir = TestProfile::create()?;
    let mut env = EnvironmentData::empty(EnvironmentName::new("workspace".into()));
    let group = env.add_group(dir.0.clone(), None);
    let chat = saved_chat()?;
    env.archive.chats.push(LooseChat {
        group,
        home: ChatHome::Gone,
        session_name: "Tests".into(),
        closed: std::time::SystemTime::now(),
        chat: chat.clone(),
    });
    let path = LayoutFile::State.path_in(&dir.0);
    let state = RuntimeState {
        environments: vec![env],
        ..RuntimeState::default()
    };
    let bytes = serde_json::to_vec(&state)?;
    std::fs::write(&path, &bytes)?;
    let conn = connect_in(&dir.0)?.ok_or("busy")?;
    let (layout, _) = crate::runtime::profile::read_layout(&dir.0)?;
    let selection = Selection {
        source: std::sync::Arc::new(layout.state.environments[0].archive.clone()),
        group,
        target: Target::Chat(chat.terminal),
    };
    conn.client.handle().settle().wait_timeout(SETTLE_TIMEOUT)?;
    assert_eq!(std::fs::read(&path)?, bytes);
    let (_, id) = selection.reopen(&conn.client, "workspace", &dir.0)?;
    assert!(selection.reopen(&conn.client, "workspace", &dir.0).is_err());
    drop(conn);
    dir.wait_for_shutdown()?;
    let next = connect_in(&dir.0)?.ok_or("lock still held")?;
    let persisted = next
        .client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(SETTLE_TIMEOUT)?;
    let workspace = &persisted.environments[0];
    assert!(workspace.archive.is_empty());
    assert_eq!(workspace.nodes.len(), 1);
    let node = &workspace.nodes[0];
    assert_eq!(node.id, id);
    assert_eq!(node.resume.as_ref(), Some(&chat.resume));
    assert_eq!(node.choice, chat.choice);
    assert_eq!(node.title, chat.title);
    drop(next);
    dir.wait_for_shutdown()?;
    Ok(())
}

#[test]
fn reopened_shell_is_idle_until_start_and_keeps_its_directory_across_restart(
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::{
        features::session::terminal,
        runtime::mutations::archive::{Selection, Target},
    };
    use krad_domain::{ArchivedSession, ArchivedSessionId, ArchivedShell, NodeKind, RuntimeState};
    let dir = TestProfile::create()?;
    let project = dir.0.canonicalize()?;
    let cwd = project.join("nested");
    std::fs::create_dir(&cwd)?;
    let mut env = EnvironmentData::empty(EnvironmentName::new("workspace".into()));
    let group = env.add_group(project.clone(), None);
    let id = ArchivedSessionId(1);
    env.archive.sessions.push(ArchivedSession {
        id,
        group,
        name: "Demo".into(),
        look: krad_domain::SessionLook::default(),
        closed: std::time::SystemTime::now(),
        chats: vec![saved_chat()?],
        shells: vec![ArchivedShell {
            title: "Build".into(),
            cwd: Some(cwd.clone()),
        }],
        files: vec![krad_domain::OpenFile {
            path: cwd.join("main.rs"),
            view: krad_domain::FileView::Edit,
            pinned: true,
        }],
        lead: None,
        workers: Vec::new(),
        cloud: None,
    });
    let selection = Selection {
        source: std::sync::Arc::new(env.archive.clone()),
        target: Target::Session(id),
        group,
    };
    std::fs::write(
        LayoutFile::State.path_in(&dir.0),
        serde_json::to_vec(&RuntimeState {
            environments: vec![env],
            ..RuntimeState::default()
        })?,
    )?;
    let conn = connect_in(&dir.0)?.ok_or("busy")?;
    let (data, chat) = selection.reopen(&conn.client, "workspace", &project)?;
    let shell = data
        .nodes
        .iter()
        .find(|node| node.kind == NodeKind::Terminal)
        .ok_or("no terminal")?;
    let session = data.session_of(chat).ok_or("no session")?;
    assert_eq!(data.session_of(shell.id), Some(session));
    assert_eq!(
        conn.client
            .handle()
            .snapshot(Scope::Runtime)
            .wait_timeout(SETTLE_TIMEOUT)?
            .terminals
            .len(),
        0
    );
    drop(conn);
    dir.wait_for_shutdown()?;
    let next = connect_in(&dir.0)?.ok_or("busy")?;
    let target = terminal::start::Target {
        host: krad_domain::Host::Local,
        key: krad_protocol::AgentRef {
            environment: data.name,
            terminal: shell.id,
        },
        root: project,
        session,
    };
    let mut model = terminal::Model::default();
    let query = model.sync_target(Some(target)).ok_or("query")?;
    let watch = terminal::start::start(&next.client, query).ok_or("watch")?;
    let snapshot = next
        .client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(SETTLE_TIMEOUT)?;
    assert_eq!(snapshot.terminals.len(), 0);
    check_pinned_file(&snapshot.environments[0], session, &cwd)?;
    assert!(snapshot.environments[0]
        .nodes
        .iter()
        .any(|node| node.id == shell.id && node.title == "Build"));
    let krad_protocol::TerminalCommand::Open {
        cwd: Some(path), ..
    } = watch.prepare(terminal::Action::Start)?
    else {
        return Err("missing launch directory".into());
    };
    assert_eq!(path, cwd);
    drop(watch);
    drop(next);
    dir.wait_for_shutdown()?;
    Ok(())
}

fn check_pinned_file(
    workspace: &EnvironmentData,
    session: krad_domain::SessionId,
    cwd: &std::path::Path,
) -> Result<(), &'static str> {
    let file = workspace
        .nodes
        .iter()
        .find(|node| node.kind == krad_domain::NodeKind::File)
        .ok_or("missing pinned file")?;
    assert_eq!(workspace.session_of(file.id), Some(session));
    assert!(file
        .file
        .as_ref()
        .is_some_and(|file| file.pinned && file.path == cwd.join("main.rs")));
    Ok(())
}

#[test]
fn desktop_panes_and_focus_survive_a_passive_rune_visit() -> Result<(), Box<dyn std::error::Error>>
{
    use krad_domain::{
        PaneId, RuntimeState, SessionPanes, SessionSpec, SnapZone, TerminalId, TerminalNode,
    };
    use krad_store::{open_layout_in, LayoutOpening};

    let dir = TestProfile::create()?;
    let mut env = EnvironmentData::empty(EnvironmentName::new("workspace".into()));
    let group = env.add_group(dir.0.clone(), None);
    env.new_session(Some(group), SessionSpec::default());
    let ids = [1, 2, 3].map(TerminalId);
    for id in ids {
        let mut node: TerminalNode =
            serde_json::from_str(r#"{"id":1,"title":"Chat","kind":"Chat","state":"Idle"}"#)?;
        node.group = Some(group);
        node.id = id;
        env.nodes.push(node);
    }
    let mut panes = SessionPanes::single(vec![ids[2], ids[1], ids[0]]);
    panes
        .snap(ids[0], PaneId(0), SnapZone::Left)
        .map_err(|_| "split")?;
    panes.show(ids[1]);
    let session = &mut env.sessions[0];
    session.tabs.reconcile(&ids);
    session.panes = panes.clone();
    session.last_chat = Some(ids[2]);
    let mut state = RuntimeState::default();
    state.environments.push(env);
    let bytes = serde_json::to_vec(&state)?;
    let view = br#"{"active":"workspace","unknown_view_field":123,"environments":[{"name":"workspace","focus":2}]}"#;
    let state_path = LayoutFile::State.path_in(&dir.0);
    let view_path = LayoutFile::View.path_in(&dir.0);
    fs::write(&state_path, &bytes)?;
    fs::write(&view_path, view)?;

    let (layout, _) = crate::runtime::profile::read_layout(&dir.0)?;
    let profile = crate::runtime::profile::Profile::from(layout);
    let projected = &profile.environments[0].groups[0].sessions[0];
    assert_eq!(
        projected
            .panes
            .iter()
            .map(|pane| pane.id)
            .collect::<Vec<_>>(),
        [ids[0], ids[2], ids[1]]
    );
    assert_eq!(projected.last_chat, Some(ids[2]));
    assert_eq!(projected.focused, Some(ids[1]));
    let mut detail = crate::features::session::Model::default();
    assert_eq!(detail.active(projected), Some(2));
    detail.select_pane(1);
    assert_eq!(detail.active(projected), Some(1));

    let connection = connect_in(&dir.0)?.ok_or("busy")?;
    connection
        .client
        .handle()
        .settle()
        .wait_timeout(SETTLE_TIMEOUT)?;
    drop(connection);
    dir.wait_for_shutdown()?;
    let desktop = open_layout_in(&dir.0);
    assert!(matches!(desktop.opening, LayoutOpening::Read));
    assert_eq!(
        desktop.layout.state.environments[0].sessions[0].panes,
        panes
    );
    assert_eq!(desktop.layout.view.environments[0].focus, Some(ids[1]));
    assert_eq!(fs::read(state_path)?, bytes);
    assert_eq!(fs::read(view_path)?, view);
    Ok(())
}
