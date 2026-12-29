use super::*;
use crate::features::chat::WorkerTarget;

fn with_worker() -> EnvironmentData {
    let mut env = workspace();
    let worker = chat(TerminalId(22), "Review");
    let terminal = worker.terminal;
    let mut lead = krad_domain::SessionLead::new(AgentPreset::ClaudeCode, None);
    lead.terminal = Some(FIRST);
    lead.workers.push(krad_domain::Worker {
        terminal,
        task: "Review implementation".into(),
        session: None,
        reports_to: None,
        led_by: None,
        reopen: Some(krad_domain::WorkerReopen {
            group: Some(env.groups[1].id),
            harness: worker.harness,
            resume: worker.resume.clone(),
            choice: worker.choice.clone(),
        }),
        spent: krad_domain::Spend::default(),
    });
    let saved = &mut env.archive.sessions[0];
    saved.lead = Some(lead);
    saved.workers.push(worker);
    env
}

#[test]
fn archived_worker_opens_in_its_own_project_without_becoming_a_lead_tab() -> Result {
    let env = with_worker();
    let terminal = env.archive.sessions[0].workers[0].terminal;
    let mut rt = scene(env.clone(), Bridge::for_project(env)?);
    wait(&mut rt);
    open(&mut rt);
    press(&mut rt, "archived-0");
    wait(&mut rt);
    assert_eq!(rt.state.home.archive.error(), None);
    let primary = rt.state.home.tab_session().ok_or("no lead")?;
    assert_eq!(primary.panes.len(), 2);
    assert_eq!(primary.panes[0].id, FIRST);
    let project = &rt
        .state
        .home
        .environment()
        .ok_or("missing environment")?
        .groups[1];
    let session = project
        .sessions
        .first()
        .and_then(|s| s.id)
        .ok_or("no worker")?;
    let environment = rt
        .state
        .home
        .environment()
        .ok_or("missing environment")?
        .id
        .clone();
    let target = WorkerTarget {
        session,
        chat: krad_protocol::AgentRef {
            environment: krad_domain::EnvironmentName::new(environment),
            terminal,
        },
    };
    rt.update(|s, _| s.home.open_worker(&target));
    rt.frame(FRAME);
    let restored = rt.state.home.tab_session().ok_or("missing selection")?;
    assert_eq!(restored.id, Some(session));
    assert_eq!(restored.panes.len(), 1);
    assert_eq!(restored.panes[0].id, terminal);
    Ok(())
}

#[test]
fn worker_only_archive_focuses_the_surviving_chat() -> Result {
    let mut env = with_worker();
    let saved = &mut env.archive.sessions[0];
    saved.chats.clear();
    saved.lead.as_mut().ok_or("missing lead")?.terminal = None;
    let terminal = saved.workers[0].terminal;
    let mut rt = scene(env.clone(), Bridge::for_project(env)?);
    wait(&mut rt);
    open(&mut rt);
    press(&mut rt, "archived-0");
    wait(&mut rt);
    assert_eq!(rt.state.home.archive.error(), None);
    assert_eq!(
        rt.state
            .home
            .tab_session()
            .ok_or("missing selection")?
            .panes[0]
            .id,
        terminal
    );
    Ok(())
}

fn reopened_team() -> std::result::Result<Runtime<State>, Box<dyn std::error::Error>> {
    let env = with_worker();
    let mut rt = scene(env.clone(), Bridge::for_project(env)?);
    wait(&mut rt);
    open(&mut rt);
    press(&mut rt, "archived-0");
    wait(&mut rt);
    assert_eq!(rt.state.home.archive.error(), None);
    let lead = rt.state.home.tab_session().and_then(|s| s.id);
    let lead = lead.ok_or("missing lead")?;
    let start = Instant::now();
    while rt
        .state
        .home
        .bridge
        .linked_chats("office", lead, krad_runtime::CloseMode::Delete)
        .is_empty()
    {
        assert!(start.elapsed() < Duration::from_secs(10), "no linked chat");
        wait(&mut rt);
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(rt)
}

fn session_counts(rt: &Runtime<State>) -> std::result::Result<Vec<usize>, &'static str> {
    let env = rt.state.home.environment().ok_or("missing workspace")?;
    Ok(env.groups.iter().map(|g| g.sessions.len()).collect())
}

fn delete_from_sidebar(rt: &mut Runtime<State>, row: &str) -> Result {
    let ([x, y, w, h], _) = rt.presented(row).ok_or("missing sidebar row")?;
    let (x, y) = (x + w / 2., y + h / 2.);
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(FRAME);
    press(rt, "Delete session…");
    Ok(())
}

#[test]
fn deleting_a_lead_says_and_closes_its_linked_agents_in_every_project() -> Result {
    let mut rt = reopened_team()?;
    assert_eq!(session_counts(&rt)?, [1, 1]);
    delete_from_sidebar(&mut rt, "rail-session-0-0")?;
    let detail = rt.state.home.archive.confirmation.as_ref();
    let detail = &detail.ok_or("missing confirmation")?.detail;
    assert!(detail.contains("Its linked agent closes with it."));
    press(&mut rt, "archive-confirm");
    wait(&mut rt);
    assert_eq!(rt.state.home.archive.error(), None);
    assert_eq!(session_counts(&rt)?, [0, 0]);
    Ok(())
}

#[test]
fn deleting_a_linked_session_keeps_its_lead_selected() -> Result {
    let mut rt = reopened_team()?;
    let lead = rt.state.home.tab_session().and_then(|s| s.id);
    delete_from_sidebar(&mut rt, "rail-session-1-0")?;
    press(&mut rt, "archive-confirm");
    wait(&mut rt);
    assert_eq!(rt.state.home.archive.error(), None);
    assert_eq!(session_counts(&rt)?, [1, 0]);
    assert_eq!(rt.state.home.tab_session().and_then(|s| s.id), lead);
    Ok(())
}
