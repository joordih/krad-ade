use super::*;

fn ready_state() -> Result<Box<State>, Box<dyn std::error::Error>> {
    let Setup { mut rt, .. } = setup()?;
    wait_for_chat(&mut rt);
    Ok(Box::new(std::mem::take(&mut rt.state)))
}

fn narrow_header(
    state: Box<State>,
    width: f32,
    leading: f32,
    trailing: f32,
) -> Result<Box<State>, Box<dyn std::error::Error>> {
    let mut window = Runtime::new(
        *state,
        crate::view,
        (width, 650.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    let mut chrome = rune::ChromeInsets::default();
    chrome.leading = leading;
    chrome.trailing = trailing;
    window.set_chrome_insets(chrome);
    window.set_strict_keys(true);
    window.frame(0.);
    let mut end = leading;
    let tab = crate::test_support::tab_key(&window, 0);
    for key in [
        "Change view",
        "Chat tabs",
        tab.as_str(),
        "New chat tab",
        "Workspaces",
        "Attention",
    ] {
        let (bounds, _) = window
            .presented(key)
            .ok_or_else(|| format!("{key} missing at {width}"))?;
        assert!(
            bounds[0] >= end && bounds[2] > 0.,
            "{key} at {width} {bounds:?}"
        );
        end = bounds[0] + bounds[2];
    }
    assert!(end <= width - trailing);
    assert!(window.find(&format!("close-{tab}")).is_some());
    for key in ["Show side panel", "chat-send"] {
        let (bounds, _) = window
            .presented(key)
            .ok_or_else(|| format!("{key} missing at {width}"))?;
        assert!(
            bounds[0] >= 0. && bounds[0] + bounds[2] <= width,
            "{key} at {width} {bounds:?}"
        );
    }
    Ok(Box::new(std::mem::take(&mut window.state)))
}

#[test]
fn narrow_headers_keep_the_active_chat_close_control_and_plus(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut state = ready_state()?;
    for (width, leading, trailing) in [
        (420., 78., 0.),
        (480., 78., 0.),
        (540., 78., 0.),
        (590., 78., 0.),
        (610., 78., 0.),
        (590., 0., 130.),
        (590., 0., 0.),
    ] {
        state = narrow_header(state, width, leading, trailing)?;
    }
    Ok(())
}

#[test]
fn plus_composes_before_creating_the_chat_in_the_same_session(
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::test_support::press;
    let Setup {
        mut rt, session, ..
    } = setup()?;
    rt.frame(0.);
    press(&mut rt, "New chat tab");
    rt.settle_all();
    assert!(rt.state.home.inline_draft());
    assert!(!rt.state.home.creation.pending());
    let (draft, tab) = (
        crate::test_support::draft_key(&rt),
        crate::test_support::tab_key(&rt, 0),
    );
    for name in [
        draft.as_str(),
        tab.as_str(),
        "home-arcade",
        "new-chat-draft",
        "Choose harness",
        "Choose model",
    ] {
        assert!(rt.find(name).is_some(), "missing {name}");
    }
    rt.key(rune::KeyEvent {
        key: rune::Key::Text("tab prompt".into()),
        mods: rune::Mods::NONE,
    });
    rt.frame(0.);
    press(&mut rt, "Choose harness");
    press(&mut rt, "start-harness-1");
    assert_eq!(rt.state.home.start_chat.harness, AgentPreset::Codex);
    press(&mut rt, "Choose model");
    press(&mut rt, "start-model-1");
    rt.key(rune::KeyEvent {
        key: rune::Key::Text("custom-id".into()),
        mods: rune::Mods::NONE,
    });
    rt.frame(0.);
    press(&mut rt, "Use model");
    assert_eq!(
        rt.state
            .home
            .start_chat
            .choice
            .as_ref()
            .map(krad_domain::ModelId::as_str),
        Some("custom-id")
    );
    press(&mut rt, "Choose harness");
    press(&mut rt, "start-harness-3");
    assert!(rt.state.home.start_chat.choice.is_none());
    assert_eq!(rt.state.home.start_chat.draft.text, "tab prompt");
    press(&mut rt, "Send");
    settle(&mut rt);
    rt.frame(0.);
    assert!(rt.find("home-arcade").is_none());
    assert!(rt.find(&crate::test_support::draft_key(&rt)).is_none());
    let home = &rt.state.home;
    assert_eq!(home.creation.problem(), None);
    let saved = home.tab_session().ok_or("missing session")?;
    assert_eq!(saved.id, Some(session));
    assert_eq!(saved.panes.len(), 2);
    assert_eq!(home.detail.active(saved), Some(1));
    assert_eq!(home.start_chat.draft.text, "home draft");

    rt.frame(0.016);
    wait_for_chat(&mut rt);
    let home = &rt.state.home;
    let key = home.chat_key().ok_or("missing chat")?;
    assert_eq!(
        home.bridge.current_model(&key).map(|pair| pair.0),
        Some(AgentPreset::Gateway)
    );
    Ok(())
}

#[test]
fn switching_from_the_draft_tab_preserves_both_messages() -> Result<(), Box<dyn std::error::Error>>
{
    let Setup { mut rt, .. } = setup()?;
    rt.frame(0.);
    let type_text = |rt: &mut Runtime<State>, text: &str| {
        rt.key(rune::KeyEvent {
            key: rune::Key::Text(text.into()),
            mods: rune::Mods::default(),
        });
        rt.frame(0.016);
    };
    wait_for_chat(&mut rt);
    crate::test_support::press(&mut rt, "chat-draft");
    type_text(&mut rt, "first");
    crate::test_support::press(&mut rt, "New chat tab");
    type_text(&mut rt, "new message");
    assert_eq!(rt.state.home.start_chat.draft.text, "new message");
    crate::test_support::press_tab(&mut rt, 0);
    rt.update(|s, tx| {
        s.home.poll(tx);
    });
    rt.frame(0.016);
    wait_for_chat(&mut rt);
    assert_eq!(rt.state.home.chat.draft_text(), "first");
    assert!(rt.find("home-arcade").is_none());
    let draft = crate::test_support::draft_key(&rt);
    crate::test_support::press(&mut rt, &draft);
    assert!(rt.find("home-arcade").is_some());
    assert_eq!(rt.state.home.start_chat.draft.text, "new message");
    crate::test_support::press(&mut rt, "Close draft tab");
    assert_eq!(rt.state.home.page, Page::Session);
    assert_eq!(rt.state.home.start_chat.draft.text, "home draft");
    Ok(())
}

fn wait_for_chat(rt: &mut Runtime<State>) {
    let started = Instant::now();
    while rt.find("chat-send").is_none() {
        assert!(started.elapsed() < DEADLINE, "chat never opened");
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.016);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn home_with_an_attachment() -> Result<Box<State>, Box<dyn std::error::Error>> {
    let Setup { mut rt, .. } = setup()?;
    rt.update(|s, tx| {
        s.home.new_chat(tx);
        s.home
            .start_chat
            .restore_images(vec![crate::features::chat::Offer::File(
                "snapshot.png".into(),
            )]);
        s.home.start_chat.choice =
            krad_domain::ModelId::parse("provider/a-very-long-custom-model-name");
    });
    Ok(Box::new(std::mem::take(&mut rt.state)))
}

fn narrow_home(state: Box<State>, width: f32) -> Result<Box<State>, Box<dyn std::error::Error>> {
    let mut window = Runtime::new(
        *state,
        crate::view,
        (width, 650.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    window.set_strict_keys(true);
    window.frame(0.);
    for key in [
        "new-chat-composer",
        "new-chat-attach",
        "remove-new-image-0",
        "Choose harness",
        "Choose model",
        "Choose permission",
        "Send",
        "Cancel",
        "Command palette",
        "Review my diff",
    ] {
        let (bounds, _) = window
            .presented(key)
            .ok_or_else(|| format!("missing {key}"))?;
        assert!(
            bounds[0] >= 0. && bounds[2] > 0. && bounds[0] + bounds[2] <= width,
            "{key} at {width} {bounds:?}"
        );
    }
    for key in ["Choose harness", "Choose model", "Choose permission"] {
        crate::test_support::press(&mut window, key);
        window.settle_all();
        window.frame(0.);
        let (bounds, _) = window
            .presented("start-chat-picker")
            .ok_or("missing popup")?;
        assert!(
            bounds[0] >= 0. && bounds[0] + bounds[2] <= width,
            "{key} at {width} {bounds:?}"
        );
        crate::test_support::press(&mut window, key);
    }
    Ok(Box::new(std::mem::take(&mut window.state)))
}

#[test]
fn narrow_home_keeps_attachments_pickers_and_send_inside_the_window(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut state = home_with_an_attachment()?;
    for width in [420., 540., 680., 760.] {
        state = narrow_home(state, width)?;
    }
    Ok(())
}

#[test]
fn palette_opens_a_sibling_or_a_separate_composer_on_request(
) -> Result<(), Box<dyn std::error::Error>> {
    let Setup {
        mut rt, session, ..
    } = setup()?;
    wait_for_chat(&mut rt);
    let choose = |rt: &mut Runtime<State>, title: &str| {
        rt.update(crate::shell::commands::open_palette);
        rt.frame(0.);
        for key in [rune::Key::Text(title.into()), rune::Key::Enter] {
            rt.key(rune::KeyEvent {
                key,
                mods: rune::Mods::NONE,
            });
            rt.frame(0.);
        }
    };
    choose(&mut rt, "New chat tab");
    assert!(rt.state.home.inline_draft());
    assert!(rt.state.home.cancel_chat_tab());
    let current = rt.state.home.tab_session().ok_or("missing session")?;
    assert_eq!(current.id, Some(session));
    assert_eq!(current.panes.len(), 1);
    assert_eq!(rt.state.home.detail.active(current), Some(0));
    choose(&mut rt, "Compose in Home");
    assert_eq!(rt.state.home.page, Page::NewChat);
    assert_eq!(rt.state.home.start_chat.draft.text, "");
    assert!(rt.state.home.cancel_chat_tab());
    assert_eq!(rt.state.home.start_chat.draft.text, "home draft");
    assert_eq!(rt.state.home.tab_session().map(|s| s.panes.len()), Some(1));
    Ok(())
}

#[test]
fn draft_follows_its_session_and_is_available_from_tab_history(
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::test_support::press;
    let Setup { mut rt, index, .. } = setup()?;
    rt.set_strict_keys(true);
    rt.frame(0.);
    press(&mut rt, "New chat tab");
    press(&mut rt, "Choose harness");
    press(&mut rt, "start-harness-1");
    rt.key(rune::KeyEvent {
        key: rune::Key::Text("remember".into()),
        mods: rune::Mods::NONE,
    });
    rt.frame(0.);
    press(&mut rt, "Chat tabs");
    press(&mut rt, "choose-pane-0");
    assert_eq!(rt.state.home.page, Page::Session);
    assert!(rt.find(&crate::test_support::draft_key(&rt)).is_some());
    rt.update(|s, _| s.home.open_in_group(0, 1 - index));
    rt.frame(0.);
    assert!(rt.find(&crate::test_support::draft_key(&rt)).is_none());
    rt.update(|s, _| s.home.open_in_group(0, index));
    rt.frame(0.);
    press(&mut rt, "Chat tabs");
    press(&mut rt, "choose-pane-1");
    assert_eq!(rt.state.home.start_chat.harness, AgentPreset::Codex);
    assert_eq!(rt.state.home.start_chat.draft.text, "remember");
    crate::test_support::press_tab(&mut rt, 0);
    press(&mut rt, "Close draft tab");
    assert!(rt.find(&crate::test_support::draft_key(&rt)).is_none());
    assert_eq!(rt.state.home.selected(), Some(index));
    press(&mut rt, "New chat tab");
    assert_eq!(rt.state.home.start_chat.draft.text, "remember");
    Ok(())
}

#[test]
fn compact_draft_survives_settings_and_switches_through_history(
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::test_support::press;
    let Setup { mut rt, index, .. } = setup()?;
    wait_for_chat(&mut rt);
    let mut window = Runtime::new(
        std::mem::take(&mut rt.state),
        crate::view,
        (420., 700.),
        Env::new(true, 1.),
    );
    let mut chrome = rune::ChromeInsets::default();
    chrome.leading = 78.;
    window.set_chrome_insets(chrome);
    window.set_strict_keys(true);
    window.frame(0.);
    press(&mut window, "New chat tab");
    window.update(|s, _| {
        s.home.start_chat.draft.replace_text("from settings");
        s.home.open_settings(None);
    });
    window.frame(0.);
    assert!(window.find("home-arcade").is_none());
    window.update(|s, tx| s.home.leave_settings(tx));
    window.frame(0.);
    assert_eq!(window.state.home.selected(), Some(index));
    assert!(window.find("Close draft tab").is_some());
    assert!(window
        .find(&crate::test_support::tab_key(&window, 0))
        .is_none());
    press(&mut window, "Chat tabs");
    press(&mut window, "choose-pane-0");
    assert!(window
        .find(&crate::test_support::tab_key(&window, 0))
        .is_some());
    assert!(window
        .find(&crate::test_support::draft_key(&window))
        .is_none());
    press(&mut window, "Chat tabs");
    press(&mut window, "choose-pane-1");
    assert_eq!(window.state.home.start_chat.draft.text, "from settings");
    assert!(window
        .find(&crate::test_support::draft_key(&window))
        .is_some());
    assert!(window.find("Choose model").is_some());
    Ok(())
}

#[cfg(debug_assertions)]
mod handoff;

#[test]
fn team_orchestration_picker_applies_and_disables_without_sending(
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::test_support::press;
    let Setup { mut rt, .. } = setup()?;
    wait_for_chat(&mut rt);
    rt.set_strict_keys(true);
    rt.update(|s, _| s.home.chat.restore_draft("unchanged".into()));
    press(&mut rt, "chat-team");
    let (panel, _) = rt.presented("team-dialog").ok_or("missing dialog")?;
    let (button, _) = rt.presented("Use in this chat").ok_or("missing action")?;
    let margin = panel[1] + panel[3] - button[1] - button[3];
    assert!((margin - 16.).abs() <= 1., "bottom padding {margin}");
    press(&mut rt, "team-agent-1");
    press(&mut rt, "team-agent-option-1-1");
    press(&mut rt, "team-offer-1-0");
    press(&mut rt, "team-effort-1");
    press(&mut rt, "team-effort-option-1-3");
    press(&mut rt, "team-effort-3");
    press(&mut rt, "team-effort-option-3-1");
    press(&mut rt, "Use in this chat");
    let team = rt.state.home.chat.team.as_ref().ok_or("missing team")?;
    assert_eq!(team.roles[0].0, AgentPreset::Gateway);
    assert_eq!(team.roles[1].0, AgentPreset::Codex);
    assert_eq!(
        team.efforts,
        [
            None,
            Some(krad_domain::Effort::High),
            None,
            Some(krad_domain::Effort::Low)
        ]
    );
    press(&mut rt, "chat-team");
    press(&mut rt, "Use solo");
    assert!(rt.state.home.chat.team.is_none());
    assert_eq!(rt.state.home.chat.draft_text(), "unchanged");
    Ok(())
}

mod team;

#[test]
fn saved_columns_keep_their_positions_and_separate_drafts() -> Result<(), Box<dyn std::error::Error>>
{
    use krad_domain::{LayoutTemplate, SessionPanes};
    let Setup {
        mut rt,
        first,
        index,
        ..
    } = setup()?;
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    wait_for_chat(&mut rt);
    rt.update(|s, tx| s.home.new_chat_tab(tx));
    rt.update(|s, _| {
        s.home.start_chat.harness = AgentPreset::Gateway;
        s.home.start_chat.draft.replace_text("right prompt");
        s.home.create_chat();
    });
    settle(&mut rt);
    let key = rt.state.home.chat_key().ok_or("missing right")?;
    let second = key.terminal;
    let mut layout = SessionPanes::single(vec![first, second]);
    layout.apply_template(LayoutTemplate::TwoColumns, second, 1);
    layout.resize(layout.dividers()[0].0, 0.58);
    let Load::Ready(profile) = &mut rt.state.home.profile else {
        return Err("profile".into());
    };
    profile.environments[0].groups[0].sessions[index].layout = Some(Box::new(layout));
    rt.frame(0.);
    wait_for_chat(&mut rt);
    let left = format!("focus-chat-{}", first.0);
    let right = format!("focus-chat-{}", second.0);
    let (a, _) = rt.presented(&left).ok_or("missing left")?;
    let (b, _) = rt.presented("session-chat").ok_or("missing active")?;
    assert!(a[0] + a[2] < b[0] && a[2] > b[2]);
    rt.update(|s, _| s.home.chat.restore_draft("right draft".into()));
    crate::test_support::press(&mut rt, &left);
    rt.update(|s, tx| {
        s.home.poll(tx);
    });
    rt.frame(0.);
    wait_for_chat(&mut rt);
    assert_eq!(
        rt.state.home.chat_key().ok_or("missing left")?.terminal,
        first
    );
    assert_eq!(rt.state.home.chat.draft_text(), "");
    let (c, _) = rt.presented("session-chat").ok_or("missing focus")?;
    let (d, _) = rt.presented(&right).ok_or("missing right")?;
    assert!(c[0] + c[2] < d[0] && c[2] > d[2]);
    rt.update(|s, _| s.home.chat.restore_draft("left draft".into()));
    crate::test_support::press(&mut rt, &right);
    rt.update(|s, tx| {
        s.home.poll(tx);
    });
    rt.frame(0.);
    assert_eq!(rt.state.home.chat.draft_text(), "right draft");
    crate::test_support::press(&mut rt, &left);
    rt.update(|s, tx| {
        s.home.poll(tx);
    });
    rt.frame(0.);
    assert_eq!(rt.state.home.chat.draft_text(), "left draft");
    let start = Instant::now();
    while rt.state.home.bridge.neighbor(&key).is_err() {
        assert!(start.elapsed() < DEADLINE, "right stream missing");
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.016);
        std::thread::sleep(Duration::from_millis(5));
    }
    crate::test_support::press(&mut rt, "Show side panel");
    rt.frame(0.);
    assert!(rt.find(&right).is_none());
    assert!(rt.state.home.bridge.neighbor(&key).is_err());
    crate::test_support::press(&mut rt, "Hide side panel");
    rt.frame(0.);
    assert!(rt.find(&right).is_some());
    rt.update(|s, tx| s.home.close_chat_tab(1, tx));
    rt.frame(0.);
    assert!(rt.find(&right).is_none());
    assert!(rt.presented("session-chat").ok_or("missing focus")?.0[2] > c[2]);
    Ok(())
}
