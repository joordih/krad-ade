use super::*;
use krad_domain::{
    AgentTool, AnswerPart, ChatMessage, EnvironmentName, ShownOutput, Speaker, TerminalId,
    ToolCall, ToolKind, ToolUseId,
};
use std::{sync::Arc, time::Duration};

fn agent(kind: WorkerKind) -> Subagent {
    Subagent {
        chat: AgentRef {
            environment: EnvironmentName::new("main".into()),
            terminal: TerminalId(7),
        },
        place: None,
        session: Some(SessionId(3)),
        name: "Port the tokens".into(),
        harness: "Codex".into(),
        kind,
        status: "Idle".into(),
        model: "GPT-5".into(),
        effort: Some(Effort::High),
        line: "Tokens ported.".into(),
        since: Some(SystemTime::UNIX_EPOCH),
        until: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(125)),
        is_live: true,
        history: None,
    }
}

#[test]
fn a_row_tells_the_model_the_last_line_and_the_time_it_took() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(7_325);
    let done = agent(WorkerKind::Done);
    assert_eq!(done.detail(), "GPT-5 · Tokens ported.");
    assert_eq!(done.help(now), "Codex · GPT-5 · High · Done · 2m");
    let running = Subagent {
        status: "Working".into(),
        until: None,
        ..agent(WorkerKind::Running)
    };
    assert_eq!(running.detail(), "GPT-5 · Working");
    assert_eq!(running.took(now).as_deref(), Some("2h"));
}

#[test]
fn the_footer_counts_each_outcome() {
    let agents = [
        agent(WorkerKind::Running),
        agent(WorkerKind::Done),
        agent(WorkerKind::Done),
        agent(WorkerKind::Error),
    ];
    let shown: Vec<_> = agents.iter().collect();
    assert_eq!(
        list::summary(&shown),
        "1 working · 2 done · 1 failed · 4 subagents"
    );
    assert_eq!(list::summary(&shown[1..2]), "1 done · 1 subagent");
}

#[test]
fn a_working_row_keeps_its_latest_summary_and_a_waiting_one_says_why() {
    let running = agent(WorkerKind::Running);
    assert_eq!(list::latest(&running), "GPT-5 · Tokens ported.");
    let waiting = Subagent {
        status: "Waiting for an answer".into(),
        ..agent(WorkerKind::Waiting)
    };
    assert_eq!(list::latest(&waiting), "GPT-5 · Waiting for an answer");
}

#[test]
fn active_subagents_come_first_and_the_last_to_finish_leads_the_rest() {
    let at = |id, kind, since, until: Option<u64>| Subagent {
        chat: AgentRef {
            environment: EnvironmentName::new("main".into()),
            terminal: TerminalId(id),
        },
        since: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(since)),
        until: until.map(|until| SystemTime::UNIX_EPOCH + Duration::from_secs(until)),
        ..agent(kind)
    };
    let agents = [
        at(1, WorkerKind::Running, 10, None),
        at(2, WorkerKind::Done, 20, Some(90)),
        at(3, WorkerKind::Waiting, 30, None),
        at(4, WorkerKind::Done, 40, Some(50)),
    ];
    let order: Vec<_> = list::ordered(&agents)
        .iter()
        .map(|agent| agent.chat.terminal.0)
        .collect();
    assert_eq!(order, [3, 1, 2, 4]);
}

#[test]
fn a_group_runs_until_its_last_subagent_ends() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(600);
    let done = agent(WorkerKind::Done);
    let running = agent(WorkerKind::Running);
    assert_eq!(timeline::span(&[&done, &done], now).as_deref(), Some("2m"));
    assert_eq!(
        timeline::span(&[&done, &running], now).as_deref(),
        Some("10m")
    );
}

fn named(environment: &str, place: Option<&str>, terminal: u64, name: &str) -> Subagent {
    Subagent {
        chat: AgentRef {
            environment: EnvironmentName::new(environment.into()),
            terminal: TerminalId(terminal),
        },
        place: place.map(str::to_owned),
        name: name.into(),
        ..agent(WorkerKind::Running)
    }
}

fn spawns(calls: &[(&str, Option<(&str, bool)>)]) -> Messages {
    let mut message = ChatMessage::new(Speaker::Assistant, String::new());
    for (index, (name, output)) in calls.iter().enumerate() {
        let id = ToolUseId::from(format!("spawn-{index}").as_str());
        message.parts.push(AnswerPart::Tool(ToolCall {
            id: Some(id.clone()),
            name: AgentTool::Spawn.mcp_name(),
            kind: ToolKind::Subagent,
            summary: (*name).to_owned(),
            edits: Vec::new(),
        }));
        if let Some((text, failed)) = output {
            message.tool_outputs.insert(
                id,
                ShownOutput {
                    text: (*text).to_owned(),
                    failure: failed.then(|| "Exited with code 1".to_owned()),
                },
            );
        }
    }
    Messages::Saved([Arc::new(message)].into(), 0)
}

fn opened(agents: &[Subagent], source: &Messages) -> Vec<Option<(String, u64)>> {
    source
        .at(0)
        .tools()
        .map(|call| {
            started_by(agents, source, 0, call).map(|agent| {
                (
                    agent.chat.environment.as_str().to_owned(),
                    agent.chat.terminal.0,
                )
            })
        })
        .collect()
}

fn spot(environment: &str, terminal: u64) -> (String, u64) {
    (environment.to_owned(), terminal)
}

const HERE_7: &str = "Started worker 7 in a session of its own";
const THERE_7: &str = "Started worker 7 in the Forge environment; add --environment \"Forge\" to read, send, wait and close to follow it";

#[test]
fn a_spawn_opens_the_worker_its_answer_names_whatever_the_order_and_title() {
    let agents = [
        named("main", None, 7, "Skeptic"),
        named("main", None, 9, "Skeptic"),
        named("Forge", Some("Forge"), 7, "Skeptic"),
    ];
    let source = spawns(&[
        ("Skeptic", Some((THERE_7, false))),
        ("Skeptic", Some(("no such model", false))),
        ("Another title", Some((HERE_7, false))),
        ("Skeptic", Some((HERE_7, true))),
        (
            "Skeptic",
            Some(("Started worker 99 in a session of its own", false)),
        ),
    ]);
    assert_eq!(
        opened(&agents, &source),
        [
            Some(spot("Forge", 7)),
            None,
            Some(spot("main", 7)),
            None,
            None
        ]
    );
}

#[test]
fn a_spawn_elsewhere_opens_only_the_worker_of_that_exact_environment() {
    let lower = named("forge", Some("forge"), 7, "Skeptic");
    let source = spawns(&[("Skeptic", Some((THERE_7, false)))]);
    let both = [lower.clone(), named("Forge", Some("Forge"), 7, "Skeptic")];
    assert_eq!(opened(&both, &source), [Some(spot("Forge", 7))]);
    assert_eq!(opened(&[lower], &source), [None]);
}

#[test]
fn a_spawn_without_an_answer_opens_a_worker_only_when_no_other_could_be_meant() {
    let one = [named("main", None, 7, "Skeptic")];
    let two = [
        named("main", None, 7, "Skeptic"),
        named("main", None, 9, "Skeptic"),
    ];
    let single = spawns(&[("Skeptic", None)]);
    assert_eq!(opened(&one, &single), [Some(spot("main", 7))]);
    assert_eq!(opened(&two, &single), [None]);
    let retried = spawns(&[("Skeptic", None), ("Skeptic", None)]);
    assert_eq!(opened(&one, &retried), [None, None]);
    assert_eq!(opened(&two, &retried), [None, None]);
    let answered = spawns(&[("Skeptic", Some((HERE_7, false))), ("Skeptic", None)]);
    assert_eq!(opened(&one, &answered), [Some(spot("main", 7)), None]);
    assert_eq!(
        opened(&two, &answered),
        [Some(spot("main", 7)), Some(spot("main", 9))]
    );
}
