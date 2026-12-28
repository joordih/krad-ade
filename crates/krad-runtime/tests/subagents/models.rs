use super::support::{Lead, TestResult};
use super::tools::Tools;
use krad_domain::{AgentPreset, ModelId, TerminalId};
use serde_json::json;
use std::error::Error;

fn model_of(lead: &Lead, worker: u64) -> Result<Option<String>, Box<dyn Error>> {
    let data = lead.data()?;
    let node = data
        .nodes
        .iter()
        .find(|node| node.id == TerminalId(worker))
        .ok_or("the subagent has no node")?;
    assert_eq!(node.harness, Some(AgentPreset::Codex));
    Ok(node
        .choice
        .model
        .as_ref()
        .map(ModelId::as_str)
        .map(str::to_owned))
}

#[test]
fn a_subagent_waits_for_the_models_nobody_listed_yet() -> TestResult {
    let lead = Lead::start_slowly_listing("listing")?;
    let mut tools = Tools::of_the_lead(&lead.handle)?;
    let worker = tools
        .call(
            "agent_spawn",
            &json!({"model": "GPT 6 Luna", "task": "Check it"}),
        )?
        .worker()?;
    assert_eq!(model_of(&lead, worker)?.as_deref(), Some("gpt-6-luna"));
    Ok(())
}

#[test]
fn a_model_missing_from_the_awaited_list_starts_nothing() -> TestResult {
    let lead = Lead::start_slowly_listing("missing")?;
    let mut tools = Tools::of_the_lead(&lead.handle)?;
    let refused = tools.call(
        "agent_spawn",
        &json!({"agent": "codex", "model": "GPT 9", "task": "Check it"}),
    )?;
    assert!(
        refused.failed && refused.text.contains("gpt-6-luna"),
        "{}",
        refused.text
    );
    assert_eq!(lead.data()?.nodes.len(), 1);
    Ok(())
}

#[test]
fn a_harness_that_cannot_list_its_models_still_starts() -> TestResult {
    let lead = Lead::start("unlisted")?;
    let mut tools = Tools::of_the_lead(&lead.handle)?;
    for _ in 0..2 {
        let worker = tools
            .call(
                "agent_spawn",
                &json!({"agent": "codex", "model": "gpt-9", "task": "Check it"}),
            )?
            .worker()?;
        assert_eq!(model_of(&lead, worker)?.as_deref(), Some("gpt-9"));
    }
    Ok(())
}
