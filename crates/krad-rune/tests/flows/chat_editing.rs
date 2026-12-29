use super::*;
use crate::{
    features::chat::{timeline, Earlier, Messages},
    runtime::chat::feed::SharedPage,
};
use krad_domain::{
    AgentPreset, EnvironmentName, FileEdit, ImageFormat, RewindId, Speaker, TerminalId, ToolCall,
    ToolKind,
};
use krad_protocol::{AgentRef, ChatState};
use rune::{Env, Runtime};
use std::sync::Arc;

const QUESTION: &str = "look at [Image #1: a.png] and [Image #2: b.png]";

fn image(name: &str) -> ChatImage {
    ChatImage {
        path: name.into(),
        format: ImageFormat::Png,
    }
}

fn asked(text: &str, point: &str) -> ChatMessage {
    let mut message = ChatMessage::new(Speaker::User, text.into());
    message.rewind = Some(RewindPoint::Message(RewindId::from(point)));
    message
}

fn replied(edits: Vec<FileEdit>) -> ChatMessage {
    let mut message = ChatMessage::new(Speaker::Assistant, "done".into());
    message.parts = vec![AnswerPart::Tool(ToolCall {
        id: None,
        name: "Edit".into(),
        kind: ToolKind::Edit,
        summary: String::new(),
        edits,
    })];
    message
}

fn chat(messages: Vec<ChatMessage>) -> SharedChat {
    SharedChat {
        state: ChatState::new(AgentPreset::ClaudeCode),
        asks: Vec::new(),
        tail: SharedPage {
            chat: AgentRef {
                environment: EnvironmentName::new("one".into()),
                terminal: TerminalId(1),
            },
            from: 0,
            len: messages.len(),
            messages: messages.into_iter().collect(),
        },
    }
}

#[test]
fn an_edited_message_keeps_only_the_images_left_in_it() -> Result<(), &'static str> {
    let mut message = asked(QUESTION, "one");
    message.mentions = vec![
        Mention::Image(image("a.png")),
        Mention::Image(image("b.png")),
    ];
    let mut editing = Editing::new(&message, 2).ok_or("the message can be edited")?;
    assert_eq!(editing.text(), QUESTION);
    pictures::remove(&mut editing.draft, "0");
    let text = editing.text();
    assert_eq!(text, "look at and [Image #1: b.png]");
    let prompt = editing.prompt(&text).ok_or("the prompt has text")?;
    assert_eq!(prompt.mentions, [Mention::Image(image("b.png"))]);
    assert!(Editing::new(&ChatMessage::new(Speaker::User, "old".into()), 1).is_none());
    Ok(())
}

#[test]
fn files_are_asked_about_only_when_a_later_reply_changed_one() {
    let edit = FileEdit {
        path: "a.rs".into(),
        lines: Vec::new(),
    };
    let chat = chat(vec![
        asked("one", "1"),
        replied(vec![edit]),
        asked("two", "2"),
        replied(Vec::new()),
    ]);
    assert!(changed_files_after(&chat, 0));
    assert!(!changed_files_after(&chat, 2));
}

#[test]
fn a_sent_edit_closes_once_the_chat_is_cut_and_returns_when_refused() {
    let before = chat(vec![asked("one", "1"), replied(Vec::new())]);
    let mut model = Model::default();
    let mut edit = |stage| {
        model.begin_edit(
            &before.tail.messages[0],
            before.tail.len,
            &mut Tx::default(),
        );
        if let Some(editing) = &mut model.editing {
            editing.stage = stage;
        }
    };
    edit(Stage::Sent);
    assert!(model.follow_edit(&before, true));
    assert_eq!(
        model.editing.as_ref().map(|e| e.stage),
        Some(Stage::Writing)
    );
    if let Some(editing) = &mut model.editing {
        editing.stage = Stage::Sent;
    }
    let mut failed = before.clone();
    failed.state.working = true;
    assert!(model.follow_edit(&failed, false));
    failed.state.working = false;
    failed.state.problem = Some("The agent stopped".into());
    assert!(model.follow_edit(&failed, false));
    assert_eq!(
        model.editing.as_ref().map(|e| e.stage),
        Some(Stage::Writing)
    );
    if let Some(editing) = &mut model.editing {
        editing.stage = Stage::Sent;
    }
    let cut = chat(vec![asked("other", "1"), replied(Vec::new())]);
    assert!(model.follow_edit(&cut, false));
    assert!(model.editing.is_none());
}

#[test]
fn a_question_being_edited_shows_its_field_and_escape_leaves_it() {
    fn shown() -> Arc<SharedChat> {
        Arc::new(chat(vec![asked("one", "1"), replied(Vec::new())]))
    }
    let mut rt = Runtime::new(
        State::default(),
        |s: &State, _| {
            timeline(
                &s.home.chat,
                Messages::Live(shown()),
                false,
                Earlier::None,
                true,
            )
        },
        (700., 500.),
        Env::new(true, 1.),
    );
    rt.frame(0.);
    assert!(rt.find(FIELD).is_none());
    rt.update(|s, tx| {
        let shown = shown();
        s.home
            .chat
            .begin_edit(&shown.tail.messages[0], shown.tail.len, tx);
    });
    rt.frame(0.1);
    rt.frame(0.2);
    assert!(rt.find(FIELD).is_some());
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    rt.frame(0.3);
    assert!(rt.find(FIELD).is_none());
}
