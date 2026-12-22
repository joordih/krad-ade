use super::*;
use krad_domain::EnvironmentName;
use std::time::Duration;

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
        agent(WorkerKind::Done),
        agent(WorkerKind::Done),
        agent(WorkerKind::Error),
    ];
    assert_eq!(summary(&agents), "2 done · 1 failed · 3 subagents");
    assert_eq!(summary(&agents[..1]), "1 done · 1 subagent");
}
