use super::{edit_command, name, send_command, start, subscribed, Folder, TestResult};
use futures::executor::block_on;
use krad_domain::{
    AgentPreset, AgentState, EnvironmentData, GroupId, Host, NodeEdit, NodeField, NodeKind,
    RuntimeState, SessionEdit, SessionId, SessionLead, TerminalId, WorkerSpawn,
};
use krad_protocol::{AgentRef, ChatCommand, Command, ErrorCode, Reply, TerminalCommand};
use krad_runtime::{ArchiveAction, ArchiveChange, CloseMode, RuntimeHandle};
use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

const LEAD: TerminalId = TerminalId(1);
const MIDDLE: TerminalId = TerminalId(2);
const NESTED: TerminalId = TerminalId(3);
const OTHER: TerminalId = TerminalId(4);
const SECOND: TerminalId = TerminalId(5);
const TASK: &str = "Review the parser";
const NO_SESSION: &str = "the chat has no session";
const NO_GROUP: &str = "the project is gone";

fn lead(data: &mut EnvironmentData, chat: TerminalId) -> Result<SessionId, Box<dyn Error>> {
    let id = data.session_of(chat).ok_or(NO_SESSION)?;
    let session = data
        .sessions
        .iter_mut()
        .find(|session| session.id == id)
        .ok_or(NO_SESSION)?;
    session.lead = Some(SessionLead {
        terminal: Some(chat),
        ..SessionLead::new(AgentPreset::ClaudeCode, None)
    });
    Ok(id)
}

fn work_under(data: &mut EnvironmentData, chat: TerminalId, owner: Option<SessionId>) {
    data.open_worker_session(
        chat,
        WorkerSpawn {
            lead: owner,
            led_by: None,
            task: TASK.to_owned(),
        },
    );
}

fn team() -> Result<EnvironmentData, Box<dyn Error>> {
    let mut data = EnvironmentData::empty(name("office"));
    let group = data.add_group(PathBuf::from("/work/api"), None);
    for id in [LEAD, MIDDLE, NESTED, OTHER] {
        data.nodes.push(serde_json::from_value(serde_json::json!({
            "id": id.0, "title": "chat", "state": "Idle", "kind": "Chat",
            "group": group.0, "harness": "ClaudeCode", "resume": format!("resume-{}", id.0),
        }))?);
    }
    data.next_id = OTHER.0 + 1;
    data.enter_sessions();
    work_under(&mut data, OTHER, None);
    let first = lead(&mut data, LEAD)?;
    work_under(&mut data, MIDDLE, Some(first));
    let second = lead(&mut data, MIDDLE)?;
    work_under(&mut data, NESTED, Some(second));
    Ok(data)
}

fn close(
    data: &EnvironmentData,
    chat: TerminalId,
    mode: CloseMode,
) -> Result<ArchiveChange, Box<dyn Error>> {
    let id = data.session_of(chat).ok_or(NO_SESSION)?;
    let session = data.session(id).ok_or(NO_SESSION)?;
    let group = data.group(GroupId(1)).ok_or(NO_GROUP)?;
    Ok(ArchiveChange {
        environment: data.name.clone(),
        group: group.id,
        root: group.root.clone(),
        archive: Arc::new(data.archive.clone()),
        action: ArchiveAction::Close {
            session: id,
            name: session.name.clone(),
            panes: session
                .tiles()
                .map(|tile| (tile, NodeKind::Chat, "chat".to_owned()))
                .collect(),
            chat: None,
            linked: mode.linked(data, id),
            mode,
        },
    })
}

fn running(data: EnvironmentData, dir: &Folder) -> Result<RuntimeHandle, Box<dyn Error>> {
    let state = RuntimeState {
        environments: vec![data],
        ..RuntimeState::default()
    };
    start(state, &dir.0)
}

fn change(
    runtime: &RuntimeHandle,
    change: ArchiveChange,
) -> Result<Box<EnvironmentData>, Box<dyn Error>> {
    let changed = block_on(runtime.change_archive(Box::new(change)))??;
    assert_eq!(subscribed(runtime)?.1, vec![*changed.clone()]);
    Ok(changed)
}

fn open_chats(data: &EnvironmentData) -> Vec<TerminalId> {
    data.nodes.iter().map(|node| node.id).collect()
}

#[test]
fn deleting_a_lead_closes_its_whole_team_even_while_it_works() -> TestResult {
    let dir = Folder::new("delete-team");
    let data = team()?;
    let runtime = running(data.clone(), &dir)?;
    for terminal in [LEAD, MIDDLE, NESTED] {
        let working = NodeEdit::Set {
            terminal,
            field: NodeField::State(AgentState::Working),
        };
        let command = edit_command(&data.name, working.into());
        assert_eq!(send_command(&runtime, command)?, Reply::Accepted);
    }
    let data = subscribed(&runtime)?.1.remove(0);
    let deleted = change(&runtime, close(&data, LEAD, CloseMode::Delete)?)?;
    assert_eq!(open_chats(&deleted), [OTHER]);
    assert!(deleted.archive.is_empty());
    assert!(!deleted.has_open_workers());
    Ok(())
}

#[test]
fn deleting_a_linked_session_leaves_its_lead_open_and_unlinks_it() -> TestResult {
    let dir = Folder::new("delete-linked");
    let data = team()?;
    let runtime = running(data.clone(), &dir)?;
    let deleted = change(&runtime, close(&data, NESTED, CloseMode::Delete)?)?;
    assert_eq!(open_chats(&deleted), [LEAD, MIDDLE, OTHER]);
    assert!(deleted.worker(NESTED).is_none());
    assert!(deleted.worker(MIDDLE).is_some());
    assert!(deleted.archive.is_empty());
    Ok(())
}

#[test]
fn archiving_a_linked_session_keeps_it_in_the_archive() -> TestResult {
    let dir = Folder::new("archive-linked");
    let data = team()?;
    let runtime = running(data.clone(), &dir)?;
    let archived = change(&runtime, close(&data, NESTED, CloseMode::Archive)?)?;
    assert_eq!(open_chats(&archived), [LEAD, MIDDLE, OTHER]);
    assert!(archived.archive.holds(NESTED));
    assert!(archived.worker(NESTED).is_none());
    Ok(())
}

#[test]
fn archiving_a_lead_keeps_every_chat_it_closes() -> TestResult {
    let dir = Folder::new("archive-team");
    let data = team()?;
    let runtime = running(data.clone(), &dir)?;
    let archived = change(&runtime, close(&data, LEAD, CloseMode::Archive)?)?;
    assert!(archived.archive.holds(LEAD));
    assert!(archived.archive.holds(MIDDLE));
    assert_eq!(open_chats(&archived), [NESTED, OTHER]);
    assert!(archived.session_of(NESTED).is_some());
    Ok(())
}

#[test]
fn a_team_that_changed_since_the_confirmation_is_left_open() -> TestResult {
    let dir = Folder::new("stale-team");
    let data = team()?;
    let runtime = running(data.clone(), &dir)?;
    let mut order = close(&data, LEAD, CloseMode::Delete)?;
    if let ArchiveAction::Close { linked, .. } = &mut order.action {
        linked.pop();
    }
    assert!(block_on(runtime.change_archive(Box::new(order)))?.is_err());
    assert_eq!(subscribed(&runtime)?.1, vec![data]);
    Ok(())
}

fn close_chats(
    data: &EnvironmentData,
    chats: &[TerminalId],
) -> Result<ArchiveChange, Box<dyn Error>> {
    let group = data.group(GroupId(1)).ok_or(NO_GROUP)?;
    Ok(ArchiveChange {
        environment: data.name.clone(),
        group: group.id,
        root: group.root.clone(),
        archive: Arc::default(),
        action: ArchiveAction::CloseChats(chats.to_vec()),
    })
}

fn set_state(runtime: &RuntimeHandle, data: &EnvironmentData, chat: TerminalId) -> TestResult {
    let working = NodeEdit::Set {
        terminal: chat,
        field: NodeField::State(AgentState::Working),
    };
    let command = edit_command(&data.name, working.into());
    assert_eq!(send_command(runtime, command)?, Reply::Accepted);
    Ok(())
}

#[test]
fn closing_the_only_chat_of_a_session_keeps_the_session_even_while_it_works() -> TestResult {
    let dir = Folder::new("close-working");
    let data = team()?;
    let session = data.session_of(OTHER).ok_or(NO_SESSION)?;
    let runtime = running(data.clone(), &dir)?;
    set_state(&runtime, &data, OTHER)?;
    let closed = change(&runtime, close_chats(&data, &[OTHER])?)?;
    assert_eq!(open_chats(&closed), [LEAD, MIDDLE, NESTED]);
    assert!(closed.session(session).is_none());
    assert_eq!(closed.archive.sessions.len(), 1);
    assert!(closed.archive.holds(OTHER));
    Ok(())
}

#[test]
fn closing_one_chat_of_a_session_leaves_the_others_open() -> TestResult {
    let dir = Folder::new("close-one");
    let mut data = team()?;
    data.close_session(data.session_of(OTHER).ok_or(NO_SESSION)?);
    let session = data.session_of(LEAD).ok_or(NO_SESSION)?;
    data.nodes.push(serde_json::from_value(serde_json::json!({
        "id": SECOND.0, "title": "chat", "state": "Idle", "kind": "Chat",
        "group": 1, "harness": "ClaudeCode", "resume": "resume-second",
    }))?);
    data.next_id = SECOND.0 + 1;
    data.active_session = Some(session);
    data.place_terminal(SECOND, Some(LEAD));
    let runtime = running(data.clone(), &dir)?;
    let closed = change(&runtime, close_chats(&data, &[SECOND])?)?;
    assert_eq!(open_chats(&closed), [LEAD, MIDDLE, NESTED]);
    assert!(closed.session(session).is_some());
    assert_eq!(closed.archive.chats[0].chat.terminal, SECOND);
    Ok(())
}

#[test]
fn a_chat_that_never_started_closes_without_a_trace() -> TestResult {
    let dir = Folder::new("close-empty");
    let mut data = team()?;
    for node in &mut data.nodes {
        if node.id == OTHER {
            node.resume = None;
        }
    }
    let runtime = running(data.clone(), &dir)?;
    let closed = change(&runtime, close_chats(&data, &[OTHER])?)?;
    assert_eq!(open_chats(&closed), [LEAD, MIDDLE, NESTED]);
    assert!(closed.archive.is_empty());
    Ok(())
}

#[test]
fn a_lead_stays_open_while_its_team_works_and_so_does_a_worker() -> TestResult {
    let dir = Folder::new("close-busy-team");
    let data = team()?;
    let runtime = running(data.clone(), &dir)?;
    set_state(&runtime, &data, MIDDLE)?;
    for chat in [LEAD, MIDDLE] {
        let order = close_chats(&data, &[chat])?;
        assert!(block_on(runtime.change_archive(Box::new(order)))?.is_err());
    }
    let kept = subscribed(&runtime)?.1.remove(0);
    assert_eq!(open_chats(&kept), [LEAD, MIDDLE, NESTED, OTHER]);
    assert!(kept.archive.is_empty());
    Ok(())
}

#[test]
fn a_client_closes_a_chat_that_never_ran_as_a_chat_and_not_as_a_terminal() -> TestResult {
    let dir = Folder::new("client-close");
    let data = team()?;
    let session = data.session_of(OTHER).ok_or(NO_SESSION)?;
    let runtime = running(data.clone(), &dir)?;
    let chat = AgentRef {
        environment: data.name.clone(),
        terminal: OTHER,
    };
    let as_terminal = Command::Terminal(TerminalCommand::Close {
        terminal: chat.clone(),
    });
    assert!(matches!(
        send_command(&runtime, as_terminal)?,
        Reply::Refused {
            code: ErrorCode::NotFound,
            ..
        }
    ));
    for command in [
        Command::Chat(ChatCommand::Close { chat }),
        edit_command(&data.name, NodeEdit::Close { terminal: OTHER }.into()),
        edit_command(&data.name, SessionEdit::Close { session }.into()),
    ] {
        assert_eq!(send_command(&runtime, command)?, Reply::Accepted);
    }
    let left = subscribed(&runtime)?.1.remove(0);
    assert_eq!(open_chats(&left), [LEAD, MIDDLE, NESTED]);
    assert!(left.session(session).is_none());
    Ok(())
}

fn close_project(data: &EnvironmentData) -> Result<ArchiveChange, Box<dyn Error>> {
    Ok(ArchiveChange {
        action: ArchiveAction::CloseProject,
        ..close_chats(data, &[])?
    })
}

fn on_wsl() -> Result<EnvironmentData, Box<dyn Error>> {
    let mut data = team()?;
    data.host = Host::Wsl {
        distro: "Ubuntu".parse()?,
    };
    Ok(data)
}

#[test]
fn a_session_in_a_wsl_workspace_is_archived_like_a_local_one() -> TestResult {
    let dir = Folder::new("archive-wsl");
    let data = on_wsl()?;
    let runtime = running(data.clone(), &dir)?;
    let archived = change(&runtime, close(&data, LEAD, CloseMode::Archive)?)?;
    assert!(archived.archive.holds(LEAD));
    Ok(())
}

#[test]
fn closing_a_project_keeps_every_chat_and_gives_them_back_with_its_folder() -> TestResult {
    let dir = Folder::new("close-project");
    let data = on_wsl()?;
    let runtime = running(data.clone(), &dir)?;
    set_state(&runtime, &data, OTHER)?;
    let mut closed = change(&runtime, close_project(&data)?)?;
    assert_eq!(closed.groups, []);
    assert_eq!(closed.nodes, []);
    for chat in [LEAD, MIDDLE, NESTED, OTHER] {
        assert!(closed.archive.holds(chat), "{chat:?}");
    }
    let again = closed.add_group(PathBuf::from("/work/api"), None);
    assert_ne!(closed.archive.sessions_of(again).len(), 0);
    Ok(())
}
