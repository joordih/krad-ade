use krad_agents::{call, Caller, Request, Response, TerminalHandle};
use krad_domain::{
    EnvironmentData, EnvironmentName, Resolution, RuntimeState, TargetId, TargetKind, TerminalNode,
};
use krad_runtime::{BusSetup, EnvironmentsSetup, Runtime, RuntimeHandle, RuntimeSetup};
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

const ENVIRONMENT: &str = "main";

fn node(id: u64, title: &str) -> Result<TerminalNode, serde_json::Error> {
    serde_json::from_value(serde_json::json!({"id": id, "title": title, "state": "Idle"}))
}

fn start() -> Result<RuntimeHandle, Box<dyn Error>> {
    let mut data = EnvironmentData::empty(EnvironmentName::new(ENVIRONMENT.to_owned()));
    let group = data.add_group(std::env::temp_dir(), None);
    data.nodes = vec![
        node(4, "Claude Code · 4")?,
        node(7, "Docs")?,
        node(9, "docs")?,
    ];
    for node in &mut data.nodes {
        node.group = Some(group);
    }
    data.enter_sessions();
    Ok(Runtime::start(RuntimeSetup {
        bus: Some(BusSetup::default()),
        environments: EnvironmentsSetup {
            state: RuntimeState {
                environments: vec![data],
                ..RuntimeState::default()
            },
            file: None,
        },
        ..RuntimeSetup::default()
    })?)
}

fn ask(
    runtime: &RuntimeHandle,
    from: &Caller,
    request: Request,
) -> Result<Response, Box<dyn Error>> {
    let endpoint = &runtime.bus().ok_or("no bus")?.endpoint;
    Ok(call(
        &endpoint.address.to_string(),
        &endpoint.token,
        from,
        request,
    )?)
}

fn resolutions(response: Response) -> Result<Vec<Resolution>, Box<dyn Error>> {
    let Response::Resolved(resolved) = response else {
        return Err(format!("not a resolution: {response:?}").into());
    };
    Ok(resolved.into_iter().map(|found| found.resolution).collect())
}

#[test]
fn terminals_resolve_by_id_label_and_position_and_name_their_candidates() -> TestResult {
    let runtime = start()?;
    let from = Caller::Terminal(TerminalHandle {
        environment: ENVIRONMENT.to_owned(),
        terminal: 4,
    });
    let resolved = resolutions(ask(
        &runtime,
        &from,
        Request::Resolve {
            kinds: vec![TargetKind::Terminal],
            queries: vec![
                "4".to_owned(),
                "claude code · 4".to_owned(),
                "docs".to_owned(),
                "nobody".to_owned(),
            ],
        },
    )?)?;
    let ids: Vec<Option<TargetId>> = resolved
        .iter()
        .map(|resolution| match resolution {
            Resolution::Resolved { target } => Some(target.id.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(ids[0], Some(TargetId::Number(4)));
    assert_eq!(ids[1], Some(TargetId::Number(4)));
    let Resolution::Ambiguous { candidates } = &resolved[2] else {
        return Err("two tabs are called docs".into());
    };
    assert_eq!(candidates.len(), 2);
    assert_eq!(resolved[3], Resolution::NotFound);

    let completed = ask(
        &runtime,
        &Caller::Client,
        Request::Complete {
            kinds: vec![TargetKind::Terminal],
            prefix: "do".to_owned(),
        },
    )?;
    let Response::Completions(completions) = completed else {
        return Err(format!("not completions: {completed:?}").into());
    };
    let values: Vec<String> = completions.into_iter().map(|found| found.value).collect();
    assert_eq!(values, ["Docs", "docs"]);
    Ok(())
}
