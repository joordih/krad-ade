use super::*;
use crate::runtime::mutations::archive::{Selection, Target};
use krad_domain::{
    ArchivedSession, ArchivedSessionId, RuntimeState, SessionLead, TerminalId, Worker, WorkerReopen,
};

#[test]
fn restored_workers_stay_idle_and_linked_across_restart() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = TestProfile::create()?;
    let project = dir.0.canonicalize()?;
    let mut env = EnvironmentData::empty(EnvironmentName::new("workspace".into()));
    let group = env.add_group(project.clone(), None);
    let id = ArchivedSessionId(1);
    let chat = saved_chat()?;
    let mut worker = saved_chat()?;
    worker.terminal = TerminalId(29);
    worker.resume = "worker-run".parse().map_err(|_| "invalid resume")?;
    let mut lead = SessionLead::new(chat.harness, None);
    lead.terminal = Some(chat.terminal);
    lead.workers.push(Worker {
        terminal: worker.terminal,
        task: "Check parser".into(),
        session: None,
        reports_to: None,
        led_by: None,
        reopen: Some(WorkerReopen {
            group: Some(group),
            harness: worker.harness,
            resume: worker.resume.clone(),
            choice: worker.choice.clone(),
        }),
        spent: krad_domain::Spend::default(),
    });
    env.archive.sessions.push(ArchivedSession {
        id,
        group,
        name: "Parser".into(),
        look: krad_domain::SessionLook::default(),
        closed: std::time::SystemTime::now(),
        chats: vec![chat],
        shells: Vec::new(),
        files: Vec::new(),
        lead: Some(lead),
        workers: vec![worker.clone()],
        cloud: None,
    });
    let selection = Selection {
        source: std::sync::Arc::new(env.archive.clone()),
        target: Target::Session(id),
        group,
    };
    fs::write(
        LayoutFile::State.path_in(&dir.0),
        serde_json::to_vec(&RuntimeState {
            environments: vec![env],
            ..RuntimeState::default()
        })?,
    )?;
    let conn = connect_in(&dir.0)?.ok_or("busy")?;
    let (data, primary) = selection.reopen(&conn.client, "workspace", &project)?;
    let owner = data.session_of(primary).ok_or("missing lead")?;
    let before = conn
        .client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(SETTLE_TIMEOUT)?;
    assert_eq!(before.chats.len(), 0);
    assert_eq!(before.terminals.len(), 0);
    drop(conn);
    dir.wait_for_shutdown()?;
    let next = connect_in(&dir.0)?.ok_or("busy")?;
    let after = next
        .client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(SETTLE_TIMEOUT)?;
    assert_eq!(after.chats.len(), 0);
    assert_eq!(after.terminals.len(), 0);
    let restored = after.environments.first().ok_or("missing workspace")?;
    assert_eq!(restored.open_workers(owner), [worker.terminal]);
    let node = restored
        .nodes
        .iter()
        .find(|node| node.id == worker.terminal)
        .ok_or("missing node")?;
    assert_eq!(node.resume, Some(worker.resume));
    assert_eq!(node.choice, worker.choice);
    assert_ne!(restored.session_of(node.id), Some(owner));
    assert_eq!(
        restored.session_of(node.id),
        restored.worker(node.id).and_then(|(_, w)| w.session)
    );
    Ok(())
}
