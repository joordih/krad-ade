use super::support::{Lead, TestResult, LEAD};
use super::tools::Tools;
use krad_domain::{AgentPreset, TerminalId, WorkerOutcome};
use serde_json::json;

const FOUND: &str = "Two tabs rotate at once.";

#[test]
fn independent_roles_run_together_and_a_review_starts_from_their_results() -> TestResult {
    let mut lead = Lead::start("roles")?;
    let mut tools = Tools::of_the_lead(&lead.handle)?;
    let historian = tools
        .call(
            "agent_spawn",
            &json!({"title": "Old races", "role": "git historian", "task": "Find past races"}),
        )?
        .worker()?;
    let tester = tools
        .call(
            "agent_spawn",
            &json!({"agent": "codex", "role": "Tester", "task": "Reproduce the race"}),
        )?
        .worker()?;
    let (historian, tester) = (TerminalId(historian), TerminalId(tester));
    assert!(lead
        .first_prompt(historian)?
        .contains("Your role: git historian\n\nFind past races"));
    assert_eq!(lead.session_name(historian)?, "Old races");
    assert_eq!(lead.session_name(tester)?, "Tester");
    let data = lead.data()?;
    let harness = |id| {
        data.nodes
            .iter()
            .find(|node| node.id == id)
            .and_then(|node| node.harness)
    };
    assert_eq!(harness(historian), Some(AgentPreset::ClaudeCode));
    assert_eq!(harness(tester), Some(AgentPreset::Codex));
    let session = data.session_led_by(LEAD).ok_or("the chat leads nobody")?;
    assert_eq!(data.open_workers(session), [historian, tester]);

    lead.until_reported(&[historian.0, tester.0])?;
    let found = lead
        .reports()?
        .into_iter()
        .find(|report| report.worker == historian)
        .ok_or("the historian never reported")?;
    assert_eq!(found.outcome, WorkerOutcome::Finished);
    assert_eq!(found.reply, FOUND);
    assert_eq!(
        lead.data()?.nodes.len(),
        3,
        "nobody adds a reviewer unasked"
    );

    let reviewer = tools
        .call(
            "agent_spawn",
            &json!({
                "title": "Check it",
                "role": "skeptic",
                "task": format!("Check this finding: {}", found.reply),
            }),
        )?
        .worker()?;
    let asked = lead.first_prompt(TerminalId(reviewer))?;
    assert!(asked.contains("Your role: skeptic\n\n") && asked.contains(FOUND));
    lead.until_reported(&[reviewer])
}

#[test]
fn a_working_subagent_is_followed_steered_and_stopped_only_when_asked() -> TestResult {
    let lead = Lead::start_never_ending("stop")?;
    let mut tools = Tools::of_the_lead(&lead.handle)?;
    let worker = tools
        .call("agent_spawn", &json!({"title": "Dig", "task": "Dig"}))?
        .worker()?;
    let status = tools.call("agent_wait", &json!({"id": worker}))?;
    assert!(!status.failed && status.text.contains("still working"));
    let listed = tools.call("agent_list", &json!({}))?;
    assert!(!listed.failed && listed.text.contains(&worker.to_string()));
    let steered = tools.call(
        "agent_send",
        &json!({"id": worker, "message": "Look at the timer first"}),
    )?;
    assert!(!steered.failed, "{}", steered.text);
    let kept = tools.call("agent_close", &json!({"id": worker}))?;
    assert!(kept.failed, "{}", kept.text);
    assert_eq!(lead.data()?.nodes.len(), 2);
    let stopped = tools.call("agent_close", &json!({"id": worker, "stop": true}))?;
    assert!(!stopped.failed, "{}", stopped.text);
    assert_eq!(lead.data()?.nodes.len(), 1);
    Ok(())
}
