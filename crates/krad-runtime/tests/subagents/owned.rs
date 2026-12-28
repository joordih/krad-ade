use super::repo::committed_repo;
use super::support::{chat, Lead, TestResult, BESIDE, LEAD};
use super::tools::Tools;
use krad_domain::{TerminalId, WorkerOutcome};
use krad_protocol::{ChatCommand, Command, EventKind};
use serde_json::json;
use std::error::Error;

fn worker_of(tools: &mut Tools, given: &serde_json::Value) -> Result<TerminalId, Box<dyn Error>> {
    Ok(TerminalId(tools.call("agent_spawn", given)?.worker()?))
}

#[test]
fn a_second_chat_of_a_session_owns_the_subagents_it_starts_in_worktrees() -> TestResult {
    let repo = committed_repo("subagents-beside")?;
    let mut lead = Lead::start_beside(&repo.0)?;
    lead.until(|kind| matches!(kind, EventKind::GitRead(read) if read.git.is_some()))?;
    let first = worker_of(
        &mut Tools::of_the_lead(&lead.handle)?,
        &json!({"title": "First", "task": "Look around"}),
    )?;
    let mut tools = Tools::of(&lead.handle, BESIDE)?;
    let own = ["connect", "wrapped"]
        .map(|name| json!({"title": name, "task": "Open a pull request", "worktree": name}));
    let own = [
        worker_of(&mut tools, &own[0])?,
        worker_of(&mut tools, &own[1])?,
    ];

    let data = lead.data()?;
    let session = data.session_led_by(LEAD).ok_or("the first leads nobody")?;
    assert_eq!(data.session_led_by(BESIDE), Some(session));
    assert_eq!(data.workers_closing_with(LEAD), [first]);
    assert_eq!(data.workers_closing_with(BESIDE), own);
    let nest = data.worker_nest();
    let roots: Vec<_> = own.iter().filter_map(|id| data.group_of(*id)).collect();
    assert_eq!(roots.len(), 2);
    assert_ne!(roots[0].root, roots[1].root);
    for (worker, group) in own.iter().zip(roots) {
        assert!(group.worktree.is_some());
        assert!(nest.groups.contains(&group.id), "it is not a project");
        let at = data.session_of(*worker).ok_or("it has no session")?;
        assert_eq!(nest.leads.get(&at), Some(&session));
    }

    lead.until_reported_to(BESIDE, &own.map(|worker| worker.0))?;
    let told = lead.reports_to(LEAD)?;
    assert!(told.iter().all(|report| report.worker == first));
    let read = tools.call("agent_read", &json!({"id": own[0].0}))?;
    assert!(!read.failed, "{}", read.text);
    Ok(())
}

#[test]
fn a_stopped_subagent_is_told_as_stopped_and_not_as_failed() -> TestResult {
    let mut lead = Lead::start_stopping("stopped")?;
    let mut tools = Tools::of_the_lead(&lead.handle)?;
    let worker = worker_of(&mut tools, &json!({"role": "tester", "task": "Try it"}))?;
    lead.accepted(Command::Chat(ChatCommand::Interrupt { chat: chat(worker) }))?;
    lead.until_reported(&[worker.0])?;
    let reports = lead.reports()?;
    assert_eq!(reports[0].outcome, WorkerOutcome::Stopped);
    assert!(!reports[0].reply.contains("ede_diagnostic"));
    let messages = lead.messages(worker)?;
    assert!(messages.iter().all(|message| message.error.is_none()));
    Ok(())
}
