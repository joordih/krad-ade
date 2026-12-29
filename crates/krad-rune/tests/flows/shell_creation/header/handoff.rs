use super::*;
use crate::{
    runtime::chat::feed::{SharedChat, SharedPage},
    test_support::press,
};
#[test]
fn switch_agent_keeps_the_same_timeline_and_cancel_preserves_the_draft(
) -> Result<(), Box<dyn std::error::Error>> {
    use krad_domain::{ChatMessage, Speaker};
    let Setup {
        mut rt, session, ..
    } = setup()?;
    wait_for_chat(&mut rt);
    let home = &mut rt.state.home;
    let key = home.chat_key().ok_or("no current chat")?;
    let chat = SharedChat {
        state: krad_protocol::ChatState::new(AgentPreset::ClaudeCode),
        asks: vec![],
        tail: SharedPage {
            chat: key,
            from: 0,
            len: 2,
            messages: [
                ChatMessage::new(Speaker::User, "original question".into()),
                ChatMessage::new(Speaker::Assistant, "original answer".into()),
            ]
            .into_iter()
            .collect(),
        },
    };
    rt.update(|s, _| {
        let home = &mut s.home;
        home.bridge.snapshot_chat(&mut home.chat, chat);
        home.chat.restore_draft("next question".into());
    });
    rt.frame(0.);
    press(&mut rt, "chat-harness");
    assert!(rt.find("switch-dock").is_none());
    press(&mut rt, "chat-agent-1");
    assert!(rt.find("switch-dock").is_some());
    assert!(rt.find("home-arcade").is_none());
    press(&mut rt, "start-model-0");
    rt.settle_all();
    assert!(rt.find("handoff-preview").is_none());
    press(&mut rt, "handoff-review");
    assert!(rt.find("handoff-preview").is_some());
    assert_eq!(rt.state.home.start_chat.draft.text, "next question");
    press(&mut rt, "handoff-review");
    assert!(rt.find("handoff-preview").is_none());
    let draft = &rt.state.home.start_chat;
    assert_eq!(draft.harness, AgentPreset::Codex);
    assert!(draft.can_start(false));
    let prompt = draft.transfer_message(&[]);
    assert!(prompt.contains("> User: original question\n> Assistant: original answer"));
    assert!(prompt.ends_with("Current user message:\nnext question"));
    let (quoted, current) =
        crate::features::chat::start::split_history(&prompt).ok_or("missing history")?;
    assert_eq!(current, "next question");
    assert!(quoted.contains("original answer"));
    assert!(!rt.state.home.creation.pending());
    rt.update(|s, _| s.home.start_chat.draft.replace_text("edited question"));
    press(&mut rt, "Cancel handoff");
    assert_eq!(rt.state.home.chat.draft_text(), "edited question");
    assert_eq!(
        rt.state
            .home
            .tab_session()
            .ok_or("missing session")?
            .panes
            .len(),
        1
    );
    assert_eq!(
        rt.state.home.tab_session().ok_or("no session")?.id,
        Some(session)
    );
    assert!(rt.find(&crate::test_support::draft_key(&rt)).is_none());
    assert!(rt.find("chat-draft").is_some());
    assert_eq!(rt.state.home.start_chat.draft.text, "home draft");
    // A resumed provider may return the handoff prompt as its first visible message.
    let key = rt.state.home.chat_key().ok_or("missing resumed chat")?;
    for earlier in [true, false] {
        let mut state = krad_protocol::ChatState::new(AgentPreset::Codex);
        state.earlier = earlier;
        let resumed = SharedChat {
            state,
            asks: vec![],
            tail: SharedPage {
                chat: key.clone(),
                from: 0,
                len: 1,
                messages: [ChatMessage::new(Speaker::User, prompt.clone())]
                    .into_iter()
                    .collect(),
            },
        };
        rt.update(|s, _| {
            let home = &mut s.home;
            home.bridge.snapshot_chat(&mut home.chat, resumed);
        });
        rt.frame(0.);
        rt.settle_all();
        assert!(rt.find("history-0").is_some());
        assert_eq!(rt.find("restored-turn-0").is_some(), !earlier);
        assert_eq!(rt.find("restored-turn-1").is_some(), !earlier);
        assert!(rt.find("restored-turn-2").is_none());
    }
    Ok(())
}

fn source_chat(key: krad_protocol::AgentRef, answers: usize, working: bool) -> SharedChat {
    use krad_domain::{ChatMessage, Speaker};
    let mut state = krad_protocol::ChatState::new(AgentPreset::Codex);
    state.working = working;
    let messages: Vec<ChatMessage> =
        std::iter::once(ChatMessage::new(Speaker::User, "question".into()))
            .chain(
                (0..answers)
                    .map(|index| ChatMessage::new(Speaker::Assistant, format!("answer {index}"))),
            )
            .collect();
    SharedChat {
        state,
        asks: vec![],
        tail: SharedPage {
            chat: key,
            from: 0,
            len: messages.len(),
            messages: messages.into_iter().collect(),
        },
    }
}

fn show(rt: &mut Runtime<State>, chat: SharedChat) {
    rt.update(|s, _| {
        let home = &mut s.home;
        home.bridge.snapshot_chat(&mut home.chat, chat);
        home.poll_switch();
    });
    rt.frame(0.);
}

#[test]
fn a_switch_outlives_the_turn_its_chat_starts_and_carries_what_it_said(
) -> Result<(), Box<dyn std::error::Error>> {
    let Setup { mut rt, .. } = setup()?;
    wait_for_chat(&mut rt);
    let key = rt.state.home.chat_key().ok_or("no current chat")?;
    show(&mut rt, source_chat(key.clone(), 1, false));
    rt.update(|s, tx| {
        s.home.chat.restore_draft("next question".into());
        s.home.switch_agent(AgentPreset::ClaudeCode, tx);
    });
    rt.frame(0.);
    press(&mut rt, "start-model-0");
    assert_eq!(rt.state.home.start_chat.harness, AgentPreset::ClaudeCode);
    assert!(rt.state.home.start_chat.can_start(false));

    show(&mut rt, source_chat(key.clone(), 1, true));
    assert!(rt.find("switch-dock").is_some());
    assert_eq!(rt.state.home.start_chat.draft.text, "next question");
    assert!(!rt.state.home.start_chat.can_start(false));

    show(&mut rt, source_chat(key, 2, false));
    assert!(rt.find("switch-dock").is_some());
    let draft = &rt.state.home.start_chat;
    assert!(draft.can_start(false));
    assert!(draft.transfer_message(&[]).contains("answer 1"));
    Ok(())
}

#[test]
fn a_working_chat_can_prepare_its_switch() -> Result<(), Box<dyn std::error::Error>> {
    let Setup { mut rt, .. } = setup()?;
    wait_for_chat(&mut rt);
    let key = rt.state.home.chat_key().ok_or("no current chat")?;
    show(&mut rt, source_chat(key, 1, true));
    press(&mut rt, "chat-harness");
    press(&mut rt, "chat-agent-0");
    assert!(rt.find("switch-dock").is_some());
    assert_eq!(rt.state.home.start_chat.harness, AgentPreset::ClaudeCode);
    Ok(())
}

#[test]
fn a_switch_without_a_chosen_model_leaves_the_chat_with_its_agent(
) -> Result<(), Box<dyn std::error::Error>> {
    let Setup { mut rt, .. } = setup()?;
    wait_for_chat(&mut rt);
    let key = rt.state.home.chat_key().ok_or("no current chat")?;
    show(&mut rt, source_chat(key, 1, false));
    rt.update(|s, _| s.home.chat.restore_draft("next question".into()));
    rt.frame(0.);

    press(&mut rt, "chat-harness");
    assert!(rt.find("chat-model-picker").is_some());
    assert!(rt.find("switch-dock").is_none());
    press(&mut rt, "chat-agent-0");
    assert!(rt.find("switch-dock").is_some());
    press(&mut rt, "start-agent-1");
    assert!(rt.find("switch-dock").is_none());
    assert!(rt.find("chat-model-picker").is_some());

    press(&mut rt, "chat-agent-0");
    rt.update(|s, tx| {
        s.home.close_start_picker(tx);
    });
    rt.frame(0.);
    assert!(rt.find("switch-dock").is_none());
    assert!(rt.find("chat-harness").is_some());
    assert_eq!(rt.state.home.chat.draft_text(), "next question");
    Ok(())
}
