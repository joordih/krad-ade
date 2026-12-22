use super::acp_support::{acp_start, main_name, runtime_with, script, settings_for, PROCESS_ENV};
use super::chat_support::{
    chat, fake_runner, live_config, start_runtime, start_with, Ask as _, ChatFeed, TestResult,
};
use krad_chat::{new_session_id, ChatBackend, LiveSession};
use krad_domain::{
    AcpAgent, AgentPreset, AnswerPart, AskAnswer, AskKind, AskVerdict, AttentionKind,
    AttentionTarget, EnvironmentData, Prompt,
};
use krad_protocol::{AttentionCommand, ChatAskId, ChatCommand, Command, EventKind, Reply};
use krad_runtime::ChatLaunch;
use std::sync::PoisonError;
use std::time::Duration;

const ASK_HARNESS: &str = "tests/fixtures/fake-harness/claude-ask";
const ASK_STAY: &str = "tests/fixtures/fake-harness/claude-ask-stay";
const ASK_EXIT: &str = "tests/fixtures/fake-harness/claude-ask-exit";
const ACP_ASK_TWO: &str = "tests/fixtures/fake-harness/acp-ask-two";
const ACP_PARENT_CHILD: &str = "tests/fixtures/fake-harness/acp-parent-child-ask";
const ACP_WITHDRAW_OTHER: &str = "tests/fixtures/fake-harness/acp-withdraw-other";
const NO_AGENT_ID: &str = "the fake agent id is valid";
const WAIT: Duration = Duration::from_secs(10);

fn send(id: &krad_protocol::AgentRef, text: &str) -> Command {
    Command::Chat(ChatCommand::Send {
        chat: id.clone(),
        prompt: Prompt::from(text),
    })
}

fn answer_allow(id: &krad_protocol::AgentRef, ask: ChatAskId) -> Command {
    Command::Chat(ChatCommand::AnswerAsk {
        chat: id.clone(),
        ask,
        answer: AskAnswer::Allow,
    })
}

fn target(id: &krad_protocol::AgentRef) -> AttentionTarget {
    AttentionTarget::new(id.environment.clone(), id.terminal)
}

fn dismiss(id: &krad_protocol::AgentRef) -> Command {
    Command::Attention(AttentionCommand::Dismiss { target: target(id) })
}

fn has_cancelled_ask(mirror: &krad_protocol::ChatMirror) -> bool {
    mirror.messages.iter().any(|message| {
        message.parts.iter().any(|part| {
            matches!(
                part,
                AnswerPart::Ask(outcome) if outcome.verdict == AskVerdict::Cancelled
            )
        })
    })
}

fn acp_harness_with_claude(
    script: &str,
) -> Result<krad_runtime::ChatStart, Box<dyn std::error::Error>> {
    let agent = AcpAgent {
        id: "fake".parse().map_err(|_| NO_AGENT_ID)?,
        name: "Fake".to_owned(),
        program: "acp-agent".to_owned(),
        args: Vec::new(),
        env: Vec::new(),
        terminal: None,
    };
    let harness = AgentPreset::Acp(agent.id);
    Ok(start_with(
        harness,
        ChatLaunch::from(ChatBackend::Claude(live_config(fake_runner(script)))),
        LiveSession::Start(new_session_id()),
    ))
}

fn acp_script_start(
    relative: &str,
) -> Result<(krad_runtime::ChatStart, krad_runtime::RuntimeHandle), Box<dyn std::error::Error>> {
    let (script_path, agent) = script(relative)?;
    let runtime = runtime_with(
        settings_for(agent.clone())?,
        EnvironmentData::empty(main_name()),
        None,
    )?;
    let start = acp_start(
        script_path,
        agent,
        std::env::temp_dir(),
        LiveSession::Start(new_session_id()),
    );
    Ok((start, runtime))
}

fn answer_of(event: EventKind) -> Option<ChatAskId> {
    match event {
        EventKind::ChatAsk(ask) => Some(ask.ask),
        _ => None,
    }
}

#[test]
fn closing_an_acp_chat_before_its_answer_is_confirmed_records_it_cancelled() -> TestResult {
    let runtime = start_runtime()?;
    let mut feed = ChatFeed::follow(&runtime)?;
    let id = chat(41);
    runtime.open_chat(id.clone(), acp_harness_with_claude(ASK_STAY)?);
    assert_eq!(runtime.send_now(send(&id, "List it"))?, Reply::Accepted);
    let ask = answer_of(feed.until(|event| matches!(event, EventKind::ChatAsk(_)))?)
        .ok_or("the chat asked")?;
    assert_eq!(runtime.send_now(answer_allow(&id, ask))?, Reply::Accepted);
    feed.until(
        |event| matches!(event, EventKind::ChatAskSettled { ask: settled, .. } if *settled == ask),
    )?;
    assert!(!has_cancelled_ask(&feed.mirror(&id)?));
    assert_eq!(
        runtime.send_now(Command::Chat(ChatCommand::Close { chat: id.clone() }))?,
        Reply::Accepted
    );
    feed.until(|event| matches!(event, EventKind::ChatClosed { .. }))?;
    assert!(feed.saw(|event| matches!(
        event,
        EventKind::ChatMessageChanged { message, .. } if message.parts.iter().any(|part| matches!(
            part,
            AnswerPart::Ask(outcome) if outcome.verdict == AskVerdict::Cancelled
        ))
    )));
    Ok(())
}

#[test]
fn a_worker_that_dies_before_confirming_an_answer_records_it_cancelled_once() -> TestResult {
    let runtime = start_runtime()?;
    let mut feed = ChatFeed::follow(&runtime)?;
    let id = chat(42);
    runtime.open_chat(id.clone(), acp_harness_with_claude(ASK_EXIT)?);
    assert_eq!(runtime.send_now(send(&id, "List it"))?, Reply::Accepted);
    let ask = answer_of(feed.until(|event| matches!(event, EventKind::ChatAsk(_)))?)
        .ok_or("the chat asked")?;
    assert_eq!(runtime.send_now(answer_allow(&id, ask))?, Reply::Accepted);
    feed.until_chat(&id, |mirror| {
        !mirror.state.working
            && mirror.messages.len() == 2
            && !mirror.messages[1].running
            && has_cancelled_ask(mirror)
    })?;
    let cancelled = feed
        .mirror(&id)?
        .messages
        .iter()
        .flat_map(|message| message.parts.iter())
        .filter(|part| {
            matches!(
                part,
                AnswerPart::Ask(outcome) if outcome.verdict == AskVerdict::Cancelled
            )
        })
        .count();
    assert_eq!(cancelled, 1);
    Ok(())
}

#[test]
fn concurrent_asks_raise_each_kind_and_the_newest_one() -> TestResult {
    let _process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let (start, runtime) = acp_script_start(ACP_ASK_TWO)?;
    let mut feed = ChatFeed::follow(&runtime)?;
    let id = chat(43);
    runtime.open_chat(id.clone(), start);
    assert_eq!(runtime.send_now(send(&id, "go"))?, Reply::Accepted);
    feed.until(|event| {
        matches!(
            event,
            EventKind::AttentionRaised(notice) if notice.kind == AttentionKind::Permission
        )
    })?;
    assert!(feed.saw(|event| matches!(
        event,
        EventKind::AttentionRaised(notice) if notice.kind == AttentionKind::Ask
    )));
    let mirror = feed.mirror(&id)?;
    assert_eq!(mirror.asks.len(), 2);
    assert!(matches!(mirror.asks[0].kind, AskKind::Questions(_)));
    assert!(matches!(mirror.asks[1].kind, AskKind::AcpPermission { .. }));
    let snapshot = futures::executor::block_on(runtime.snapshot(krad_protocol::Scope::Runtime))?;
    let kinds: Vec<AttentionKind> = snapshot
        .attention
        .waiting
        .iter()
        .map(|entry| entry.kind)
        .collect();
    assert_eq!(kinds, [AttentionKind::Permission]);
    assert_eq!(
        runtime.send_now(Command::Chat(ChatCommand::Interrupt { chat: id.clone() }))?,
        Reply::Accepted
    );
    feed.until(|event| matches!(event, EventKind::AttentionLeft { .. }))?;
    let deadline = std::time::Instant::now() + WAIT;
    loop {
        if feed.mirror(&id)?.asks.is_empty() {
            break;
        }
        if std::time::Instant::now() >= deadline {
            return Err("the asks never settled".into());
        }
        let _ = feed.until(|_| true)?;
    }
    let snapshot = futures::executor::block_on(runtime.snapshot(krad_protocol::Scope::Runtime))?;
    assert!(
        snapshot.attention.waiting.is_empty(),
        "{:?}",
        snapshot.attention
    );
    Ok(())
}

#[test]
fn dismissing_an_acp_chat_s_attention_and_interrupting_does_not_raise_its_child_ask_again(
) -> TestResult {
    let _process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let (start, runtime) = acp_script_start(ACP_PARENT_CHILD)?;
    let mut feed = ChatFeed::follow(&runtime)?;
    let id = chat(44);
    runtime.open_chat(id.clone(), start);
    assert_eq!(runtime.send_now(send(&id, "go"))?, Reply::Accepted);
    feed.until(|event| {
        matches!(
            event,
            EventKind::AttentionRaised(notice) if notice.kind == AttentionKind::Permission
        )
    })?;
    assert_eq!(feed.mirror(&id)?.asks.len(), 2);
    assert_eq!(runtime.send_now(dismiss(&id))?, Reply::Accepted);
    feed.until(|event| matches!(event, EventKind::AttentionLeft { .. }))?;
    assert_eq!(
        runtime.send_now(Command::Chat(ChatCommand::Interrupt { chat: id.clone() }))?,
        Reply::Accepted
    );
    let mut settled = 0;
    let mut raised_after_dismiss = false;
    let deadline = std::time::Instant::now() + WAIT;
    while settled < 1 || feed.mirror(&id)?.asks.len() != 1 {
        if std::time::Instant::now() >= deadline {
            return Err("the parent ask never settled".into());
        }
        let event = feed.until(|_| true)?;
        match event {
            EventKind::ChatAskSettled { .. } => settled += 1,
            EventKind::AttentionRaised(_) => raised_after_dismiss = true,
            _ => {}
        }
    }
    std::thread::sleep(Duration::from_millis(100));
    let snapshot = futures::executor::block_on(runtime.snapshot(krad_protocol::Scope::Runtime))?;
    assert!(!raised_after_dismiss);
    assert!(
        snapshot.attention.waiting.is_empty(),
        "{:?}",
        snapshot.attention
    );
    Ok(())
}

#[test]
fn dismissing_a_claude_permission_and_interrupting_does_not_raise_it_again() -> TestResult {
    let runtime = start_runtime()?;
    let mut feed = ChatFeed::follow(&runtime)?;
    let id = chat(45);
    runtime.open_chat(
        id.clone(),
        start_with(
            AgentPreset::ClaudeCode,
            ChatLaunch::from(ChatBackend::Claude(live_config(fake_runner(ASK_HARNESS)))),
            LiveSession::Start(new_session_id()),
        ),
    );
    assert_eq!(runtime.send_now(send(&id, "List it"))?, Reply::Accepted);
    let ask = answer_of(feed.until(|event| matches!(event, EventKind::ChatAsk(_)))?)
        .ok_or("the chat asked")?;
    assert!(matches!(
        feed.until(|event| matches!(event, EventKind::AttentionRaised(_)))?,
        EventKind::AttentionRaised(notice) if notice.kind == AttentionKind::Permission
    ));
    assert_eq!(runtime.send_now(dismiss(&id))?, Reply::Accepted);
    feed.until(|event| matches!(event, EventKind::AttentionLeft { .. }))?;
    assert_eq!(
        runtime.send_now(Command::Chat(ChatCommand::Interrupt { chat: id.clone() }))?,
        Reply::Accepted
    );
    std::thread::sleep(Duration::from_millis(200));
    let mirror = feed.mirror(&id)?;
    assert_eq!(mirror.asks.len(), 1);
    assert_eq!(mirror.asks[0].ask, ask);
    assert!(matches!(mirror.asks[0].kind, AskKind::Permission { .. }));
    let snapshot = futures::executor::block_on(runtime.snapshot(krad_protocol::Scope::Runtime))?;
    assert!(
        snapshot.attention.waiting.is_empty(),
        "{:?}",
        snapshot.attention
    );
    Ok(())
}

#[test]
fn withdrawing_one_ask_does_not_raise_the_attention_of_the_other_after_dismissal() -> TestResult {
    let _process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let (start, runtime) = acp_script_start(ACP_WITHDRAW_OTHER)?;
    let mut feed = ChatFeed::follow(&runtime)?;
    let id = chat(46);
    runtime.open_chat(id.clone(), start);
    assert_eq!(runtime.send_now(send(&id, "go"))?, Reply::Accepted);
    feed.until(|event| {
        matches!(
            event,
            EventKind::AttentionRaised(notice) if notice.kind == AttentionKind::Permission
        )
    })?;
    let mirror = feed.mirror(&id)?;
    assert_eq!(mirror.asks.len(), 2);
    let first = mirror.asks[0].ask;
    let second = mirror.asks[1].ask;
    assert_eq!(runtime.send_now(dismiss(&id))?, Reply::Accepted);
    feed.until(|event| matches!(event, EventKind::AttentionLeft { .. }))?;
    let mut raised_after_dismiss = false;
    let deadline = std::time::Instant::now() + WAIT;
    loop {
        let mirror = feed.mirror(&id)?;
        if mirror.asks.len() == 1 && mirror.asks[0].ask == second {
            break;
        }
        if std::time::Instant::now() >= deadline {
            return Err("the first ask never withdrew".into());
        }
        let event = feed.until(|_| true)?;
        if matches!(event, EventKind::AttentionRaised(_)) {
            raised_after_dismiss = true;
        }
        let _ = (event, first);
    }
    std::thread::sleep(Duration::from_millis(100));
    let snapshot = futures::executor::block_on(runtime.snapshot(krad_protocol::Scope::Runtime))?;
    assert!(!raised_after_dismiss, "{:?}", snapshot.attention);
    assert!(
        snapshot.attention.waiting.is_empty(),
        "{:?}",
        snapshot.attention
    );
    Ok(())
}
