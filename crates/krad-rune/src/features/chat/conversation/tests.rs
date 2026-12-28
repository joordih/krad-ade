use super::{chevron_turn, COPY_REPLY};
use crate::{
    features::chat::{view, Messages},
    State,
};
use krad_domain::{AnswerPart, ChatMessage, Speaker, ToolCall, ToolKind};
use rune::{Env, Runtime};
use std::f32::consts::FRAC_PI_2;

const ROLE_BUTTON: &str = "button";
const MARKDOWN_REPLY: &str = "# Shortcuts\nPress **Cmd+K**.\n```\nkrad open\n```";

fn reply() -> ChatMessage {
    let mut message = ChatMessage::new(Speaker::Assistant, "Moved the bus.".into());
    message.parts = vec![
        AnswerPart::Tool(ToolCall {
            id: None,
            name: "Read".into(),
            kind: ToolKind::Read,
            summary: "runtime/src/session.rs".into(),
            edits: Vec::new(),
        }),
        AnswerPart::Text("Moved the bus.".into()),
    ];
    message
}

fn scene() -> Runtime<State> {
    let mut rt = Runtime::new(
        State::default(),
        |s, _| view(&s.home.chat, &[reply()], false, None, &[]),
        (700., 600.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_system_reduced_motion(true);
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

#[test]
fn the_group_chevron_turns_a_quarter_when_open() {
    assert!(chevron_turn(false).abs() < f32::EPSILON);
    assert!((chevron_turn(true) - FRAC_PI_2).abs() < f32::EPSILON);
}

#[test]
fn copy_reply_is_a_button_that_marks_the_reply_copied() {
    let mut rt = scene();
    assert!(rt.find_by_role(ROLE_BUTTON, COPY_REPLY).is_ok());
    rt.click_by_role(ROLE_BUTTON, COPY_REPLY);
    rt.frame(0.);
    assert!(rt
        .state
        .home
        .chat
        .copied
        .is_some_and(|(index, _)| index == crate::features::chat::ReplyId::Live(0)));
}

#[test]
fn markdown_replies_render_code_blocks_and_still_copy_the_original_text() {
    let mut rt = Runtime::new(
        State::default(),
        |s, _| {
            let message = ChatMessage::new(Speaker::Assistant, MARKDOWN_REPLY.into());
            view(&s.home.chat, &[message], false, None, &[])
        },
        (700., 600.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_system_reduced_motion(true);
    rt.set_strict_keys(true);
    rt.frame(0.);
    assert!(rt.find("code-0-0-2").is_some());
    rt.click_by_role(ROLE_BUTTON, COPY_REPLY);
    rt.frame(0.);
    assert!(rt
        .state
        .home
        .chat
        .is_copied(crate::features::chat::ReplyId::Live(0)));
}

#[test]
fn larger_text_resizes_virtual_markdown_but_keeps_the_composer_height(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut rt = Runtime::new(
        State::default(),
        |s, cx| {
            let scale = krad_domain::TextScale::new(if s.page == crate::Page::Editor {
                2.
            } else {
                1.
            });
            cx.provide(&rune::Provided::new(scale), |_| {
                let message = ChatMessage::new(Speaker::Assistant, MARKDOWN_REPLY.into());
                view(&s.home.chat, &[message], false, None, &[])
            })
        },
        (800., 800.),
        Env::new(true, 1.),
    );
    rt.set_system_reduced_motion(true);
    let measure = |rt: &mut Runtime<State>| {
        rt.frame(0.);
        rt.settle_all();
        rt.frame(0.);
        Some((
            rt.presented("code-0-0-2")?.0[3],
            rt.presented("chat-draft")?.0[3],
        ))
    };
    rt.update(|s, _| s.page = crate::Page::Session);
    let (before, input) = measure(&mut rt).ok_or("missing chat")?;
    rt.update(|s, _| s.page = crate::Page::Editor);
    let (after, draft) = measure(&mut rt).ok_or("missing enlarged chat")?;
    assert!(after > before, "{after} vs {before}");
    assert!((input - draft).abs() < 0.5);
    Ok(())
}

#[test]
fn long_tool_groups_mount_only_the_scrolled_window() {
    use crate::features::chat::{Earlier, Messages};
    use krad_domain::{ShownOutput, ToolUseId};
    use std::sync::Arc;
    const COUNT: usize = 1000;
    let mut rt = Runtime::new(
        State::default(),
        |s, _| {
            let mut message = reply();
            let id = ToolUseId::from("read");
            if let AnswerPart::Tool(call) = &mut message.parts[0] {
                call.id = Some(id.clone());
            }
            message.tool_outputs.insert(
                id,
                ShownOutput {
                    text: "result".into(),
                    failure: None,
                },
            );
            message.parts = vec![message.parts[0].clone(); COUNT];
            let messages: Arc<[Arc<ChatMessage>]> = Arc::from([Arc::new(message)]);
            super::timeline(
                &s.home.chat,
                Messages::Saved(messages, 0),
                false,
                Earlier::None,
                true,
            )
        },
        (700., 600.),
        Env::new(true, 1.),
    );
    rt.set_system_reduced_motion(true);
    rt.set_strict_keys(true);
    rt.frame(0.);
    crate::test_support::press(&mut rt, "chat-tool-0-0");
    let mounted = |rt: &Runtime<State>| {
        (0..COUNT)
            .filter(|i| rt.find(&format!("chat-tool-step-0-{i}")).is_some())
            .collect::<Vec<_>>()
    };
    let initial = mounted(&rt);
    assert!(
        !initial.is_empty() && initial.len() < COUNT / 5,
        "mounted {}",
        initial.len()
    );
    let direction = if initial.contains(&0) { -1. } else { 1. };
    for _ in 0..24 {
        rt.wheel(350., 300., direction * 120.);
        rt.frame(1. / 60.);
    }
    let scrolled = mounted(&rt);
    assert!(!scrolled.is_empty() && scrolled.len() < COUNT / 5);
    assert_ne!(initial, scrolled);
    let step = scrolled[scrolled.len() / 2];
    crate::test_support::press(&mut rt, &format!("chat-tool-step-0-{step}"));
    assert!(rt.state.home.chat.expanded_outputs.contains(&(0, step)));
}

#[test]
fn copy_feedback_expires_once_in_an_idle_chat() {
    let mut rt = scene();
    rt.click_by_role(ROLE_BUTTON, COPY_REPLY);
    rt.frame(0.);
    assert!(rt.presented("copied-reply-0").is_some());
    let start = rt
        .state
        .home
        .chat
        .copied
        .map_or_else(std::time::Instant::now, |(_, at)| at);
    rt.update(|s, _| {
        let chat = &mut s.home.chat;
        assert!(!chat.expire_copy(start));
        let end = start + super::COPY_FEEDBACK;
        assert!(chat.expire_copy(end));
        assert!(!chat.expire_copy(end));
    });
    rt.frame(0.);
    assert!(rt.presented("copy-icon-reply-0").is_some());
}

fn shown(s: &State, text: &str, running: bool) -> rune::El {
    super::adjacent_message(&s.home.chat, 1, &live_answer(text, running), 0)
}

fn live_answer(text: &str, running: bool) -> Messages {
    let mut message = ChatMessage::new(Speaker::Assistant, text.into());
    message.running = running;
    Messages::Saved(std::sync::Arc::from([std::sync::Arc::new(message)]), 0)
}

fn written(view: fn(&State, &mut rune::Cx<State>) -> rune::El, width: f32) -> Runtime<State> {
    let mut rt = Runtime::new(State::default(), view, (width, 600.), Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt.settle_all();
    rt
}

const TABLE_REPLY: &str =
    "Crates:\n\n| Crate | Role |\n|---|---|\n| `krad-chat` | Live **chats** |";

#[test]
fn a_table_is_laid_out_in_cells_and_copies_as_markdown() {
    let mut rt = written(|s, _| shown(s, TABLE_REPLY, false), 700.);
    let labels = rt.a11y_json();
    assert!(labels.contains("Live chats") && !labels.contains("|---|"));
    assert!(rt.find_by_role("columnheader", "Crate").is_ok());
    rt.click_by_role(ROLE_BUTTON, "Copy table");
    rt.frame(0.);
    assert!(rt.state.home.chat.copied.is_some());
}

#[test]
fn a_narrow_table_scrolls_instead_of_pushing_the_chat() {
    let rt = written(|s, _| shown(s, TABLE_REPLY, false), 90.);
    let Some(([_, _, scroll, _], _)) = rt.presented("table-scroll") else {
        unreachable!("the table is shown");
    };
    assert!(scroll <= 90., "{}", scroll);
}

#[test]
fn an_answer_still_arriving_hides_its_open_marks() {
    let running = written(|s, _| shown(s, "Run **cargo che", true), 700.).a11y_json();
    assert!(running.contains("Run cargo che"));
    let stopped = written(|s, _| shown(s, "Run **cargo che", false), 700.).a11y_json();
    assert!(stopped.contains("Run **cargo che"));
}

const WORDY_TABLE: &str = "| Crate | Role |\n|---|---|\n| `krad-chat` | Live chats of every harness, their questions, histories and model lists, and the engine that talks to the gateway on behalf of the app |";

#[test]
fn a_wordy_table_wraps_inside_the_chat() {
    let rt = written(|s, _| shown(s, WORDY_TABLE, false), 400.);
    let (Some((scroll, _)), Some((cell, _))) =
        (rt.presented("table-scroll"), rt.presented("cell-1-1"))
    else {
        unreachable!("the table is shown");
    };
    assert!(
        cell[0] + cell[2] <= scroll[0] + scroll[2] + 1.,
        "{cell:?} {scroll:?}"
    );
}

#[test]
fn a_running_call_with_a_long_script_takes_one_line() {
    let call = |summary: &str| ToolCall {
        id: None,
        name: "Bash".into(),
        kind: ToolKind::Shell,
        summary: summary.into(),
        edits: Vec::new(),
    };
    assert_eq!(
        super::tool_line(&call("python3 - <<'E'\nprint(1)\nE")),
        "Run python3 - <<'E' …"
    );
    assert_eq!(super::tool_line(&call("cargo check\n")), "Run cargo check");
}
