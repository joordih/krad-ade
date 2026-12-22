use crate::{
    features::{
        chat::WorkerKind,
        subagents::{row_key, Subagent, BACK, DRAFT, SEND_LABEL, STOP_LABEL},
    },
    runtime::bridge::Told,
    test_support::press,
    State,
};
use krad_domain::{AgentPreset, ChatEntry, ChatEvent};
use krad_domain::{EnvironmentName, TerminalId};
use krad_protocol::{AgentRef, HistoryAsk, HistoryCursor, HistoryPart};
use rune::{Env, Runtime};

const WORKER: TerminalId = TerminalId(7);

fn worker() -> AgentRef {
    AgentRef {
        environment: EnvironmentName::new("main".into()),
        terminal: WORKER,
    }
}

fn scene(change: impl FnOnce(&mut Subagent)) -> (Runtime<State>, Told) {
    let mut state = State::default();
    crate::scenes::snapshots::subagents(&mut state, false);
    state.home.detail.show_agents();
    let told = state.home.bridge.listen();
    let mut agents = state.home.bridge.subagents().to_vec();
    change(&mut agents[0]);
    state.home.bridge.replace_subagents(agents);
    let mut rt = Runtime::new(state, crate::view, crate::WINDOW, Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt.settle_all();
    rt.frame(0.);
    (rt, told)
}

fn open(rt: &mut Runtime<State>) {
    press(rt, &row_key(&worker()));
    rt.settle_all();
    rt.frame(0.);
}

#[test]
fn a_subagent_opens_beside_its_chat_and_takes_messages_of_its_own() {
    let (mut rt, told) = scene(|agent| agent.kind = WorkerKind::Done);
    open(&mut rt);
    assert!(rt.find("subagent-chat-7").is_some());
    assert!(rt.find(&row_key(&worker())).is_none());
    assert!(rt.find("chat-composer").is_some());
    rt.update(|s, _| s.home.subagent_draft().replace_text("Also check Windows"));
    rt.frame(0.);
    press(&mut rt, SEND_LABEL);
    assert_eq!(told.messages(), [(WORKER, "Also check Windows".to_owned())]);
    assert_eq!(rt.state.home.subagent_draft().text, "");
    press(&mut rt, BACK);
    rt.settle_all();
    assert!(rt.find(&row_key(&worker())).is_some());
}

#[test]
fn a_running_subagent_is_stopped_from_its_own_chat() {
    let (mut rt, told) = scene(|agent| agent.kind = WorkerKind::Running);
    open(&mut rt);
    assert!(rt.find(SEND_LABEL).is_none());
    press(&mut rt, STOP_LABEL);
    assert_eq!(told.stopped(), [WORKER]);
}

#[test]
fn a_closed_subagent_is_read_only() {
    let (mut rt, _told) = scene(|agent| {
        agent.kind = WorkerKind::Done;
        agent.session = None;
    });
    open(&mut rt);
    assert!(rt.find("subagent-chat-7").is_some());
    assert!(rt.find(DRAFT).is_none());
}

#[test]
fn the_permission_of_a_subagent_is_answered_from_the_chat_that_started_it() {
    let (mut rt, told) = scene(|agent| agent.kind = WorkerKind::Waiting);
    assert!(rt.find("subagent-request").is_some());
    assert!(rt.find("chat-composer").is_some());
    press(&mut rt, "chat-ask-5-Allow once");
    assert_eq!(told.answered(), [WORKER]);
}

#[test]
fn an_open_subagent_asks_in_its_own_chat_only() {
    let (mut rt, told) = scene(|agent| agent.kind = WorkerKind::Waiting);
    open(&mut rt);
    assert!(rt.find("subagent-request").is_none());
    press(&mut rt, "chat-ask-5-Deny");
    assert_eq!(told.answered(), [WORKER]);
}

#[test]
fn a_report_reads_as_a_card_that_opens_the_subagent() {
    let mut state = State::default();
    crate::scenes::snapshots::subagents(&mut state, true);
    let mut rt = Runtime::new(state, crate::view, crate::WINDOW, Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt.settle_all();
    rt.frame(0.);
    assert!(rt.find("current-question").is_some());
    press(&mut rt, "report-toggle-2-8");
    rt.settle_all();
    press(&mut rt, "report-open-2-8");
    rt.settle_all();
    rt.frame(0.);
    assert!(rt.find("subagent-chat-8").is_some());
}

#[test]
fn a_spawn_reads_as_a_row_that_opens_its_subagent() {
    let mut state = State::default();
    crate::scenes::snapshots::subagents(&mut state, true);
    let mut rt = Runtime::new(state, crate::view, crate::WINDOW, Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt.settle_all();
    rt.frame(0.);
    let row = (0..64)
        .map(|part| format!("chat-subagent-1-{part}"))
        .find(|key| rt.find(key).is_some());
    let Some(row) = row else {
        unreachable!("the spawn has a row");
    };
    press(&mut rt, &row);
    rt.settle_all();
    rt.frame(0.);
    assert!(rt.find("subagent-chat-7").is_some());
}

fn followed(state: &mut State, agents: Vec<Subagent>) {
    let lead = AgentRef {
        environment: EnvironmentName::new("main".into()),
        terminal: TerminalId(1),
    };
    state.home.bridge.replace_subagents(agents);
    state.home.follow_new_subagents(&lead);
}

#[test]
fn a_new_subagent_opens_by_itself_until_the_user_closes_the_panel() {
    let mut state = State::default();
    crate::scenes::snapshots::subagents(&mut state, false);
    let agents = state.home.bridge.subagents().to_vec();
    followed(&mut state, agents[..1].to_vec());
    assert!(
        state.home.opened_subagent().is_none(),
        "those already there stay as they were"
    );
    followed(&mut state, agents[..2].to_vec());
    assert_eq!(
        state.home.opened_subagent().map(|agent| &agent.chat),
        Some(&agents[1].chat)
    );
    state.home.close_subagent();
    state.home.detail.hide_side();
    followed(&mut state, agents);
    assert!(state.home.opened_subagent().is_none());
    assert!(!state.home.detail.agents_open());
}

#[test]
fn a_subagent_resting_since_the_last_run_shows_its_saved_conversation(
) -> Result<(), Box<dyn std::error::Error>> {
    let resume = "worker-run".parse().map_err(|_| "invalid resume")?;
    let (mut rt, told) = scene(|agent| {
        agent.kind = WorkerKind::Done;
        agent.is_live = false;
        agent.history = Some(HistoryAsk {
            chat: WORKER,
            harness: AgentPreset::Codex,
            resume,
            root: None,
            cursor: HistoryCursor::default(),
        });
    });
    open(&mut rt);
    rt.update(|s, tx| {
        s.home.poll_subagents(tx);
    });
    let entries = vec![
        ChatEntry::User {
            text: "List the crates".into(),
            preset: AgentPreset::Codex,
            model: None,
            images: Vec::new(),
        },
        ChatEntry::Event(ChatEvent::Text("There are two crates".into())),
    ];
    assert!(told.give_history(&HistoryPart::Whole { entries }));
    rt.update(|s, tx| {
        s.home.poll_subagents(tx);
    });
    rt.frame(0.);
    rt.settle_all();
    rt.frame(0.);
    let shown = rt.a11y_json();
    assert!(shown.contains("There are two crates"));
    assert!(!shown.contains(super::LOADING));
    assert!(rt.find(DRAFT).is_some());
    Ok(())
}

#[test]
fn a_subagent_without_a_conversation_does_not_look_like_it_is_loading() {
    let (mut rt, _told) = scene(|agent| {
        agent.kind = WorkerKind::Done;
        agent.is_live = false;
    });
    open(&mut rt);
    let shown = rt.a11y_json();
    assert!(shown.contains(super::NO_MESSAGES) && !shown.contains(super::LOADING));
}
