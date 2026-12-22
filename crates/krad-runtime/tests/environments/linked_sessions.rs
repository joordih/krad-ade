use super::{edit_command, name, send_command, start, subscribed, Folder, TestResult};
use futures::executor::block_on;
use krad_domain::{
    AgentPreset, AgentState, EnvironmentData, GroupId, NodeEdit, NodeField, NodeKind, RuntimeState,
    SessionId, SessionLead, TerminalId, WorkerSpawn,
};
use krad_protocol::Reply;
use krad_runtime::{ArchiveAction, ArchiveChange, CloseMode, RuntimeHandle};
use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

const LEAD: TerminalId = TerminalId(1);
const MIDDLE: TerminalId = TerminalId(2);
const NESTED: TerminalId = TerminalId(3);
const OTHER: TerminalId = TerminalId(4);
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
