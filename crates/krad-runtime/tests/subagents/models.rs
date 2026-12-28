use super::support::{Lead, TestResult, FAKE_ACP};
use super::tools::Tools;
use krad_domain::{AgentPreset, Host, ModelId, ModelOffer, TerminalId};
use krad_protocol::{Command, ModelsCommand};
use serde_json::json;
use std::error::Error;

fn model_of(lead: &Lead, worker: u64) -> Result<Option<String>, Box<dyn Error>> {
    model_on(lead, worker, AgentPreset::Codex)
}

fn model_on(
    lead: &Lead,
    worker: u64,
    harness: AgentPreset,
) -> Result<Option<String>, Box<dyn Error>> {
    let data = lead.data()?;
    let node = data
        .nodes
        .iter()
        .find(|node| node.id == TerminalId(worker))
        .ok_or("the subagent has no node")?;
    assert_eq!(node.harness, Some(harness));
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

#[test]
fn an_acp_subagent_runs_on_the_model_its_agent_offers() -> TestResult {
    let lead = Lead::start_with_acp("acp-model")?;
    let mut tools = Tools::of_the_lead(&lead.handle)?;
    let worker = tools
        .call(
            "agent_spawn",
            &json!({"agent": FAKE_ACP, "model": "Gemini Neon", "task": "Check it"}),
        )?
        .worker()?;
    let model = model_on(&lead, worker, AgentPreset::Acp(FAKE_ACP.parse()?))?;
    assert_eq!(model.as_deref(), Some("neon-1"));
    Ok(())
}

#[test]
fn antigravity_is_a_subagent_over_acp() -> TestResult {
    let lead = Lead::start("antigravity")?;
    lead.accepted(Command::Models(ModelsCommand::Keep {
        host: Host::Local,
        harness: AgentPreset::Antigravity.as_subagent(),
        models: vec![ModelOffer {
            value: "neon-1".to_owned(),
            name: "Gemini Neon".to_owned(),
            ..ModelOffer::default()
        }],
    }))?;
    let mut tools = Tools::of_the_lead(&lead.handle)?;
    for agent in ["Antigravity", "antigravity", "agy", "acp:antigravity"] {
        let refused = tools.call(
            "agent_spawn",
            &json!({"agent": agent, "model": "Gemini Argon", "task": "Check it"}),
        )?;
        assert!(
            refused.failed && refused.text.contains("neon-1"),
            "{agent}: {}",
            refused.text
        );
    }
    let unknown = tools.call(
        "agent_spawn",
        &json!({"agent": "gemini", "task": "Check it"}),
    )?;
    assert!(
        unknown.failed && unknown.text.contains("antigravity"),
        "{}",
        unknown.text
    );
    Ok(())
}
