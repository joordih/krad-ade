use crate::{
    features::{
        chat::WorkerKind,
        subagents::{row_key, Subagent, BACK},
    },
    runtime::{
        bridge::Told,
        chat::feed::{SharedChat, SharedPage},
    },
    test_support::press,
    State,
};
use krad_domain::{
    AgentPreset, AnswerPart, ChatEntry, ChatEvent, ChatMessage, PermissionMode, Prompt, Speaker,
    ToolCall, ToolKind,
};
use krad_domain::{EnvironmentName, TerminalId};
use krad_protocol::{AgentRef, ChatCommand, ChatState, HistoryAsk, HistoryCursor, HistoryPart};
use rune::{Env, Runtime};

const DRAFT: &str = "subagent-chat-draft";
const SEND: &str = "subagent-chat-send";
const STOP: &str = "subagent-chat-stop";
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
    rt.update(|s, _| {
        s.home
            .subagent_chat_mut()
            .draft_mut()
            .replace_text("Also check Windows");
    });
    rt.frame(0.);
    press(&mut rt, SEND);
    assert_eq!(told.messages(), [(WORKER, "Also check Windows".to_owned())]);
    assert_eq!(rt.state.home.subagent_chat().draft_text(), "");
    press(&mut rt, BACK);
    rt.settle_all();
    assert!(rt.find(&row_key(&worker())).is_some());
}

#[test]
fn a_running_subagent_is_stopped_from_its_own_chat() {
    let (mut rt, told) = scene(|agent| agent.kind = WorkerKind::Running);
    open(&mut rt);
    assert!(rt.find(SEND).is_none());
    press(&mut rt, STOP);
    assert_eq!(told.stopped(), [WORKER]);
}

#[test]
fn a_running_subagent_takes_a_message_and_shows_it_waiting_for_its_turn() {
    let (mut rt, told) = scene(|agent| agent.kind = WorkerKind::Running);
    open(&mut rt);
    rt.update(|s, _| {
        s.home
            .subagent_chat_mut()
            .draft_mut()
            .replace_text("Skip Windows");
    });
    rt.frame(0.);
    assert!(rt.find(STOP).is_some());
    press(&mut rt, SEND);
    assert_eq!(told.messages(), [(WORKER, "Skip Windows".to_owned())]);
    let mut state = ChatState::new(AgentPreset::Codex);
    state.working = true;
    state.queued = vec![Prompt::new("Skip Windows", Vec::new())];
    rt.update(|s, _| {
        s.home.bridge.snapshot_neighbor(SharedChat {
            state,
            asks: Vec::new(),
            tail: SharedPage {
                chat: worker(),
                from: 0,
                len: 0,
                messages: std::iter::empty().collect(),
            },
        });
    });
    rt.frame(0.);
    assert!(rt.find("subagent-chat-queued-0").is_some());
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
fn spawns_in_a_row_read_as_a_group_whose_rows_open_each_subagent() {
    let mut state = State::default();
    crate::scenes::snapshots::subagents(&mut state, true);
    let mut rt = Runtime::new(state, crate::view, crate::WINDOW, Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt.settle_all();
    rt.frame(0.);
    let shown = |rt: &Runtime<State>, prefix: &str| {
        (0..64)
            .map(|part| format!("{prefix}-1-{part}"))
            .filter(|key| rt.find(key).is_some())
            .collect::<Vec<_>>()
    };
    let groups = shown(&rt, "chat-subagents");
    assert_eq!(groups.len(), 1);
    assert!(rt
        .a11y_json()
        .contains("3 subagents, 1 working · 1 waiting · 1 done"));
    assert_eq!(shown(&rt, "chat-subagent"), Vec::<String>::new());
    press(&mut rt, &groups[0]);
    rt.settle_all();
    rt.frame(0.);
    let rows = shown(&rt, "chat-subagent");
    assert_eq!(rows.len(), 3);
    press(&mut rt, &rows[0]);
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

fn write(rt: &mut Runtime<State>, text: &str) {
    rt.update(|s, _| s.home.subagent_chat_mut().draft_mut().replace_text(text));
    rt.frame(0.);
}

fn polled_draft(rt: &mut Runtime<State>) -> String {
    rt.update(|s, tx| {
        s.home.poll_subagents(tx);
    });
    rt.state.home.subagent_chat().draft_text().to_owned()
}

#[test]
fn each_subagent_keeps_its_own_draft_across_back_and_switches() {
    let (mut rt, _told) = scene(|agent| agent.kind = WorkerKind::Done);
    let other = AgentRef {
        terminal: TerminalId(8),
        ..worker()
    };
    open(&mut rt);
    write(&mut rt, "For the first");
    press(&mut rt, BACK);
    rt.settle_all();
    rt.update(|s, _| assert!(s.home.open_subagent(&other)));
    assert_eq!(rt.state.home.subagent_chat().draft_text(), "");
    write(&mut rt, "For the second");
    rt.update(|s, _| assert!(s.home.open_subagent(&worker())));
    assert_eq!(rt.state.home.subagent_chat().draft_text(), "For the first");
    rt.update(|s, _| assert!(s.home.open_subagent(&other)));
    assert_eq!(rt.state.home.subagent_chat().draft_text(), "For the second");
}

#[test]
fn an_error_after_a_delivered_message_does_not_bring_it_back() {
    let (mut rt, _told) = scene(|agent| agent.kind = WorkerKind::Done);
    open(&mut rt);
    write(&mut rt, "Delivered");
    press(&mut rt, SEND);
    rt.update(|s, _| s.home.bridge.fail_command(&worker(), "Could not stop"));
    assert_eq!(polled_draft(&mut rt), "");
    rt.update(|s, _| {
        s.home.bridge.acknowledge(&worker(), Ok(()));
        s.home.bridge.fail_command(&worker(), "Could not stop");
    });
    assert_eq!(polled_draft(&mut rt), "");
}

#[test]
fn only_the_refused_message_returns_ahead_of_what_was_typed_since() {
    let (mut rt, _told) = scene(|agent| agent.kind = WorkerKind::Done);
    open(&mut rt);
    for text in ["First", "Second"] {
        write(&mut rt, text);
        press(&mut rt, SEND);
    }
    write(&mut rt, "Third");
    rt.update(|s, _| {
        s.home.bridge.acknowledge(&worker(), Ok(()));
        s.home.bridge.acknowledge(&worker(), Err("Refused".into()));
    });
    assert_eq!(polled_draft(&mut rt), "Second\n\nThird");
    assert_eq!(polled_draft(&mut rt), "Second\n\nThird");
}

#[test]
fn a_message_refused_after_going_back_waits_in_its_own_draft() {
    let (mut rt, _told) = scene(|agent| agent.kind = WorkerKind::Done);
    open(&mut rt);
    write(&mut rt, "Refused");
    press(&mut rt, SEND);
    press(&mut rt, BACK);
    rt.update(|s, _| s.home.bridge.acknowledge(&worker(), Err("Refused".into())));
    assert_eq!(polled_draft(&mut rt), "");
    rt.update(|s, _| assert!(s.home.open_subagent(&worker())));
    assert_eq!(rt.state.home.subagent_chat().draft_text(), "Refused");
}

#[test]
fn messages_without_an_answer_return_in_order_when_the_runtime_goes_away() {
    let (mut rt, _told) = scene(|agent| agent.kind = WorkerKind::Done);
    open(&mut rt);
    for text in ["First", "Second"] {
        write(&mut rt, text);
        press(&mut rt, SEND);
    }
    rt.update(|s, _| s.home.bridge.lose_runtime());
    assert_eq!(polled_draft(&mut rt), "First\n\nSecond");
}

fn refused_one_by_one(edits: &[&str]) -> String {
    let (mut rt, _told) = scene(|agent| agent.kind = WorkerKind::Done);
    open(&mut rt);
    for text in ["A", "B"] {
        write(&mut rt, text);
        press(&mut rt, SEND);
    }
    write(&mut rt, "C");
    let refuse = |rt: &mut Runtime<State>| {
        rt.update(|s, _| {
            s.home.bridge.acknowledge(&worker(), Err("Refused".into()));
        });
        polled_draft(rt)
    };
    assert_eq!(refuse(&mut rt), "A\n\nC");
    for text in edits {
        write(&mut rt, text);
        polled_draft(&mut rt);
    }
    refuse(&mut rt)
}

#[test]
fn messages_refused_in_separate_polls_return_in_the_order_they_were_sent() {
    assert_eq!(refused_one_by_one(&[]), "A\n\nB\n\nC");
}

#[test]
fn a_later_refusal_follows_the_returned_message_through_edits() {
    for (edits, expected) in [
        (
            &["A plus\n\nC", "A plus\n\nC too"][..],
            "A plus\n\nB\n\nC too",
        ),
        (&["é\n\nC"], "é\n\nB\n\nC"),
        (&["C"], "B\n\nC"),
        (&["", "D"], "B\n\nD"),
    ] {
        assert_eq!(refused_one_by_one(edits), expected, "{edits:?}");
    }
}

#[test]
fn separate_refusals_keep_their_order_in_a_parked_draft() {
    let (mut rt, _told) = scene(|agent| agent.kind = WorkerKind::Done);
    open(&mut rt);
    for text in ["A", "B"] {
        write(&mut rt, text);
        press(&mut rt, SEND);
    }
    write(&mut rt, "C");
    press(&mut rt, BACK);
    for _ in 0..2 {
        rt.update(|s, _| {
            s.home.bridge.acknowledge(&worker(), Err("Refused".into()));
        });
        polled_draft(&mut rt);
    }
    rt.update(|s, _| assert!(s.home.open_subagent(&worker())));
    assert_eq!(rt.state.home.subagent_chat().draft_text(), "A\n\nB\n\nC");
}

fn live(rt: &mut Runtime<State>, state: ChatState, from: usize, messages: Vec<ChatMessage>) {
    rt.update(|s, tx| {
        s.home.bridge.snapshot_neighbor(SharedChat {
            state,
            asks: Vec::new(),
            tail: SharedPage {
                chat: worker(),
                from,
                len: from + messages.len(),
                messages: messages.into_iter().collect(),
            },
        });
        s.home.poll_subagents(tx);
    });
    rt.settle_all();
    rt.frame(0.);
}

#[test]
fn a_subagent_changes_its_permissions_without_touching_the_main_chat() {
    let (mut rt, told) = scene(|agent| agent.kind = WorkerKind::Running);
    open(&mut rt);
    let mut state = ChatState::new(AgentPreset::ClaudeCode);
    state.working = true;
    state.permission_mode = Some(PermissionMode::Manual);
    live(&mut rt, state, 0, Vec::new());
    press(&mut rt, "subagent-chat-mode");
    rt.settle_all();
    rt.frame(0.);
    press(&mut rt, "chat-mode-option-1");
    rt.update(|s, tx| {
        s.home.poll_subagents(tx);
    });
    let commands = told.configured();
    assert_eq!(commands.len(), 1);
    assert!(matches!(
        &commands[0],
        ChatCommand::SetPermissionMode { chat, mode }
            if *chat == worker() && *mode != PermissionMode::Manual
    ));
    assert!(rt.state.home.chat.pending_action.is_none());
}

#[test]
fn a_subagent_folds_its_tool_calls_like_the_main_chat() {
    let (mut rt, _told) = scene(|agent| agent.kind = WorkerKind::Done);
    open(&mut rt);
    let mut answer = ChatMessage::new(Speaker::Assistant, String::new());
    for summary in ["make lint", "make verify"] {
        answer.parts.push(AnswerPart::Tool(ToolCall {
            id: None,
            name: "Bash".into(),
            kind: ToolKind::Shell,
            summary: summary.into(),
            edits: Vec::new(),
        }));
    }
    answer.parts.push(AnswerPart::Text("Both pass".into()));
    live(
        &mut rt,
        ChatState::new(AgentPreset::ClaudeCode),
        40,
        vec![ChatMessage::new(Speaker::User, "Check it".into()), answer],
    );
    let folded = rt.a11y_json();
    assert!(folded.contains("Both pass") && !folded.contains("make verify"));
    press(&mut rt, "chat-tool-41-0");
    rt.settle_all();
    rt.frame(0.);
    assert!(rt.a11y_json().contains("make verify"));
}

#[test]
fn an_image_goes_with_the_message_of_the_subagent_and_returns_when_refused() {
    let (mut rt, told) = scene(|agent| agent.kind = WorkerKind::Done);
    open(&mut rt);
    live(
        &mut rt,
        ChatState::new(AgentPreset::ClaudeCode),
        0,
        Vec::new(),
    );
    let path = "/images/one.png";
    rt.update(|s, tx| {
        s.home.bridge.attach_beside(&worker(), path);
        s.home.poll_subagents(tx);
    });
    let kept = rt.state.home.subagent_chat().pictures();
    assert_eq!(kept, [path]);
    rt.frame(0.);
    press(&mut rt, SEND);
    assert_eq!(told.pictures(), [path]);
    assert_eq!(polled_draft(&mut rt), "");
    rt.update(|s, _| s.home.bridge.acknowledge(&worker(), Err("Refused".into())));
    polled_draft(&mut rt);
    assert_eq!(rt.state.home.subagent_chat().pictures(), [path]);
}
