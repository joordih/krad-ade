use super::*;
use crate::test_support::press;
use rune::{Env, Runtime};

#[test]
fn raw_dialog_filters_selects_and_closes_without_closing_context() {
    use krad_domain::{AnswerPart, ChatMessage, Speaker, ToolCall, ToolKind};
    let user = ChatMessage::new(Speaker::User, "Hello".into());
    let mut tool = ChatMessage::new(Speaker::Assistant, String::new());
    tool.parts.push(AnswerPart::Tool(ToolCall {
        id: None,
        name: "Read".into(),
        kind: ToolKind::Read,
        summary: "longer data".into(),
        edits: vec![],
    }));
    let answer = ChatMessage::new(Speaker::Assistant, "Answer".into());
    let mut parts = Parts::default();
    for (i, msg) in [user, tool, answer].into_iter().enumerate() {
        parts.index(i, &std::sync::Arc::new(msg));
    }
    assert_eq!(parts.list[1].text(), "longer data");
    let mut rt = dialog(parts, (1200., 760.));
    assert!(rt.find("raw-dialog").is_some());
    assert!(rt.find("raw-text-1").is_some());
    press(&mut rt, "Next part");
    assert!(rt.find("raw-text-0").is_some());
    press(&mut rt, "System");
    assert!(rt.find("raw-preview").is_none());
    press(&mut rt, "Tools");
    assert!(rt.find("raw-text-1").is_some());
    press(&mut rt, "Messages");
    rt.settle_all();
    press(&mut rt, "raw-row-2");
    assert!(rt.find("raw-text-2").is_some());
    press(&mut rt, CLOSE_RAW);
    rt.settle_all();
    assert!(rt.find("raw-dialog").is_none());
    assert!(rt.state.home.detail.side.context.is_some());
}

fn dialog(parts: Parts, size: (f32, f32)) -> Runtime<State> {
    let mut state = State::default();
    state.home.detail.side.context = Some(Inspector {
        parts: parts.into(),
        ..Inspector::default()
    });
    let mut rt = Runtime::new(
        state,
        |s, cx| {
            let mut root = el().child(button(OPEN).w(100.).on_press(open));
            if let Some(dialog) = s.home.detail.raw_context(cx.window_size()) {
                root = root.child(dialog);
            }
            root
        },
        size,
        Env::new(true, 1.),
    );
    rt.set_system_reduced_motion(true);
    rt.set_strict_keys(true);
    rt.frame(0.);
    press(&mut rt, OPEN);
    rt.settle_all();
    rt
}
#[test]
fn long_raw_text_mounts_only_visible_blocks_and_copies_every_byte() {
    use krad_domain::{ChatMessage, Speaker};
    let text = "Línea de prueba 🌱\r\n".repeat(12_000);
    let mut parts = Parts::default();
    let msg = std::sync::Arc::new(ChatMessage::new(Speaker::User, text.clone()));
    parts.index(0, &msg);
    let last = parts.list[0].blocks.len() - 1;
    let mut rt = dialog(parts, (480., 700.));
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    assert!(rt.find("raw-block-0-0").is_some());
    assert!(rt.find(&format!("raw-block-0-{last}")).is_none());
    let (x, y) = rt.find("raw-text-0").unwrap_or_default();
    for _ in 0..24 {
        rt.wheel(x, y, -150.);
        rt.frame(1. / 60.);
    }
    rt.settle_all();
    assert!(rt.find("raw-block-0-0").is_none());
    press(&mut rt, "Copy context part");
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some(text.as_str())
    );
}

#[test]
fn raw_dialog_keeps_the_selected_part_visible_in_large_lists() -> Result<(), &'static str> {
    use krad_domain::{ChatMessage, Speaker};
    for size in [(480., 700.), (1200., 760.)] {
        let mut parts = Parts::default();
        for i in 0..2000 {
            let text = if i == 1950 {
                "selected ".repeat(100)
            } else {
                format!("line {i}")
            };
            let msg = std::sync::Arc::new(ChatMessage::new(Speaker::User, text));
            parts.index(i, &msg);
        }
        let mut rt = dialog(parts, size);
        let visible = |rt: &Runtime<State>, filter: u8, index: usize| -> Result<(), &'static str> {
            let (list, _) = rt
                .presented(&format!("raw-list-{filter}"))
                .ok_or("missing list")?;
            let (item, _) = rt
                .presented(&format!("raw-row-{}", index + 1))
                .ok_or("selected row not mounted")?;
            assert!(item[1] >= list[1] - 1. && item[1] + item[3] <= list[1] + list[3] + 1.);
            assert!(rt.find(&format!("raw-text-{index}")).is_some());
            Ok(())
        };
        visible(&rt, Filter::All as u8, 1950)?;
        press(&mut rt, "Messages");
        rt.settle_all();
        visible(&rt, Filter::Messages as u8, 1950)?;
        press(&mut rt, "Next part");
        rt.settle_all();
        visible(&rt, Filter::Messages as u8, 1951)?;
        assert!(rt.find("raw-row-1").is_none());
    }
    Ok(())
}

#[test]
fn raw_distribution_seeks_by_token_and_steps_by_part() -> Result<(), &'static str> {
    use crate::test_support::{focused, key};
    use krad_domain::{ChatMessage, Speaker};
    use rune::Key;

    let mut parts = Parts::default();
    let large = "large part ".repeat(128);
    for (i, text) in ["a", large.as_str(), "z"].into_iter().enumerate() {
        let msg = std::sync::Arc::new(ChatMessage::new(Speaker::User, text.into()));
        parts.index(i, &msg);
    }
    let mut rt = dialog(parts, (1200., 760.));
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    let name = "raw-position";
    let (b, _) = rt.presented(name).ok_or("missing bar")?;
    let click = |rt: &mut Runtime<State>, fraction: f32| {
        let (x, y) = (b[0] + b[2] * fraction, b[1] + b[3] / 2.);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.);
        rt.settle_all();
    };
    click(&mut rt, 0.0001);
    assert!(rt.find("raw-text-0").is_some());
    assert_eq!(focused(&rt).as_deref(), Some(name));
    key(&mut rt, Key::End);
    assert!(rt.find("raw-text-2").is_some());
    key(&mut rt, Key::Left);
    assert!(rt.find("raw-text-1").is_some());
    key(&mut rt, Key::Home);
    assert!(rt.find("raw-text-0").is_some());
    click(&mut rt, 0.85);
    assert!(rt.find("raw-text-1").is_some());
    press(&mut rt, "Copy context part");
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some(large.as_str())
    );
    Ok(())
}

#[test]
fn pending_refresh_cannot_replace_the_text_being_copied() -> Result<(), &'static str> {
    use crate::ui::Load;
    use krad_domain::{ChatMessage, Speaker};
    let parts = |text: &str| {
        let mut parts = Parts::default();
        let msg = std::sync::Arc::new(ChatMessage::new(Speaker::User, text.into()));
        parts.index(0, &msg);
        parts
    };
    let mut rt = dialog(parts("original"), (960., 740.));
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    let (sender, receiver) = std::sync::mpsc::channel();
    sender
        .send(Ok(parts("updated")))
        .map_err(|_| "send failed")?;
    rt.update(|s, tx| {
        if let Some(c) = inspector(s) {
            c.pending = Load::Pending(receiver);
            assert!(!c.poll_parts(tx));
        }
    });
    press(&mut rt, "Copy context part");
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some("original")
    );
    press(&mut rt, CLOSE_RAW);
    rt.settle_all();
    rt.update(|s, tx| assert!(inspector(s).is_some_and(|c| c.poll_parts(tx))));
    press(&mut rt, OPEN);
    rt.settle_all();
    press(&mut rt, "Copy context part");
    assert_eq!(board.text().as_deref().map(String::as_str), Some("updated"));
    rt.update(|s, _| s.home.detail.select_pane(2));
    rt.frame(0.);
    rt.settle_all();
    assert!(rt.find("raw-dialog").is_none());
    assert!(rt.state.home.detail.side.context.is_none());
    Ok(())
}

fn export_parts() -> Parts {
    use krad_domain::{AnswerPart, ChatMessage, Speaker, ToolCall, ToolKind};
    let mut parts = Parts::default();
    let mut message = ChatMessage::new(Speaker::Assistant, "UTF-8 🌱\r\nsecond".into());
    message.parts.push(AnswerPart::Tool(ToolCall {
        id: None,
        name: "Read".into(),
        kind: ToolKind::Read,
        summary: "internal tool response".into(),
        edits: vec![],
    }));
    parts.index(3, &std::sync::Arc::new(message));
    parts.first_message = 3;
    parts.total_messages = 4;
    parts.context.tokens = Some(750);
    parts
}

#[test]
fn narrow_overview_exports_all_loaded_parts() -> Result<(), Box<dyn std::error::Error>> {
    let temp = crate::features::palette::TestProject::new("context-all", &["keep.txt"])?;
    let path = temp.0.join("all.txt");
    let mut state = State::default();
    state.home.detail.side.context = Some(Inspector {
        parts: export_parts().into(),
        ..Inspector::default()
    });
    let mut rt = Runtime::new(
        state,
        |s, cx| {
            let Some(c) = &s.home.detail.side.context else {
                return el();
            };
            let metrics = super::super::Metrics {
                tokens: Some(750),
                window: Some(200_000),
                ..Default::default()
            };
            col()
                .padding(16.)
                .child(super::super::overview(c, metrics, cx.window_size().0))
                .children(c.export.status())
        },
        (320., 700.),
        Env::new(true, 1.),
    );
    rt.set_system_reduced_motion(true);
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt.settle_all();
    press(&mut rt, "Export context");
    let (_, options) = rt.file_dialog().ok_or("no save dialog")?;
    assert_eq!(options.file_name.as_deref(), Some("krad-context.txt"));
    rt.resolve_file_dialog(Some(path.clone()))?;
    wait_for_export(&mut rt, "context-saved");
    let text = std::fs::read_to_string(path)?;
    assert!(text.contains("UTF-8 🌱\r\nsecond"));
    assert!(text.contains("internal tool response"));
    Ok(())
}

#[test]
fn export_filters_private_text_handles_errors_and_ignores_stale_dialogs(
) -> Result<(), Box<dyn std::error::Error>> {
    let temp = crate::features::palette::TestProject::new("context-filtered", &["keep.txt"])?;
    let path = temp.0.join("messages.txt");
    let parts = export_parts();
    let mut rt = dialog(parts, (480., 700.));
    let export = "Export filtered context";
    press(&mut rt, "System");
    assert!(rt.find(export).is_none());
    press(&mut rt, "Messages");
    press(&mut rt, export);
    let (kind, options) = rt.file_dialog().ok_or("no save dialog")?;
    assert_eq!(kind, rune::FileDialogKind::Save);
    assert_eq!(options.file_name.as_deref(), Some("krad-messages.txt"));
    assert!(!options.add_to_recent);
    rt.resolve_file_dialog(None)?;
    rt.frame(0.);
    assert!(!path.exists());
    assert!(rt.find("context-saved").is_none());
    press(&mut rt, export);
    rt.refuse_file_dialog("unavailable");
    rt.frame(0.);
    assert!(rt.find("context-save-error").is_some());
    let existing = temp.0.join("keep.txt");
    press(&mut rt, export);
    rt.resolve_file_dialog(Some(existing.clone()))?;
    wait_for_export(&mut rt, "context-save-error");
    assert_eq!(std::fs::read_to_string(existing)?, "fn main() {}\n");
    press(&mut rt, export);
    rt.resolve_file_dialog(Some(path.clone()))?;
    wait_for_export(&mut rt, "context-saved");
    let text = std::fs::read_to_string(&path)?;
    assert!(text.contains("UTF-8 🌱\r\nsecond"));
    assert!(text.contains("messages[3]"));
    assert!(text.contains("750 tokens"));
    assert!(text.contains("3 of 4"));
    assert!(!text.contains("internal tool response"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&path)?.permissions().mode() & 0o077, 0);
    }
    press(&mut rt, "Tools");
    press(&mut rt, export);
    let tools = temp.0.join("tools.txt");
    rt.resolve_file_dialog(Some(tools.clone()))?;
    wait_for_export(&mut rt, "context-saved");
    let text = std::fs::read_to_string(tools)?;
    assert!(!text.contains("UTF-8 🌱"));
    assert!(text.contains("internal tool response"));
    press(&mut rt, export);
    rt.update(|s, _| s.home.detail.select_pane(2));
    let stale = temp.0.join("stale.txt");
    rt.resolve_file_dialog(Some(stale.clone()))?;
    rt.frame(0.);
    assert!(!stale.exists());
    Ok(())
}

fn wait_for_export(rt: &mut Runtime<State>, key: &str) {
    let start = std::time::Instant::now();
    loop {
        rt.update(|s, tx| {
            if let Some(c) = inspector(s) {
                c.export.poll(tx);
            }
        });
        rt.frame(0.);
        if rt.find(key).is_some() {
            break;
        }
        assert!(
            start.elapsed() < std::time::Duration::from_secs(5),
            "missing {key}"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
