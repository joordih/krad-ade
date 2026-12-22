use super::*;
use crate::test_support::press;
use krad_domain::{Axis, SessionPanes};
type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn wait(rt: &mut Runtime<State>) {
    let since = Instant::now();
    loop {
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.016);
        assert!(
            rt.state.home.pane_edits.error.is_none(),
            "{:?}",
            rt.state.home.pane_edits.error
        );
        if rt.state.home.can_edit_panes() {
            break;
        }
        assert!(since.elapsed() < DEADLINE);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn action(rt: &mut Runtime<State>, name: &str) -> Result {
    action_on(rt, 1, name)
}

fn action_on(rt: &mut Runtime<State>, tab: usize, name: &str) -> Result {
    let (x, y) = rt
        .find(&crate::test_support::tab_key(rt, tab))
        .ok_or("missing tab")?;
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(0.016);
    press(rt, name);
    wait(rt);
    Ok(())
}

fn saved(client: &krad_client::InProcess, session: SessionId) -> Result<SessionPanes> {
    let state = client
        .handle()
        .snapshot(krad_protocol::Scope::Runtime)
        .wait_timeout(DEADLINE)?;
    Ok(state.environments[0]
        .session(session)
        .ok_or("missing session")?
        .panes
        .clone())
}

#[test]
fn split_resize_and_join_are_confirmed_by_the_runtime() -> Result {
    let (
        Setup {
            mut rt,
            first,
            session,
            ..
        },
        client,
    ) = setup_with_client(&std::env::temp_dir())?;
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.update(|s, tx| s.home.new_chat_tab(tx));
    rt.update(|s, _| {
        s.home.start_chat.harness = AgentPreset::Gateway;
        s.home.start_chat.draft.replace_text("right prompt");
        s.home.create_chat();
    });
    settle(&mut rt);
    wait(&mut rt);
    let second = rt
        .state
        .home
        .chat_key()
        .ok_or("missing second chat")?
        .terminal;
    assert!(rt.state.home.pane_actions(first, 600., 480.).is_empty());
    let choices = rt.state.home.pane_actions(first, 600., 900.);
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0].0, "Split below");
    for (name, axis) in [("Split right", Axis::Row), ("Split below", Axis::Column)] {
        action(&mut rt, name)?;
        let layout = saved(&client, session)?;
        let (divider, direction, ratio, _) = layout.dividers()[0];
        assert_eq!(axis, direction);
        assert_ne!(layout.pane_of(first), layout.pane_of(second));
        let grip = format!("chat-divider-{}", divider.0);
        let (x, y) = rt.find(&grip).ok_or("missing divider")?;
        let (dx, dy) = if axis == Axis::Row {
            (90., 0.)
        } else {
            (0., 75.)
        };
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.016);
        rt.pointer_move(x + dx, y + dy);
        rt.frame(0.016);
        assert_eq!(saved(&client, session)?, layout);
        let (a, b) = rt.find(&grip).ok_or("lost divider")?;
        assert!(
            (a - x - dx).abs() < 4. && (b - y - dy).abs() < 4.,
            "{x} {y} -> {a} {b}"
        );
        rt.pointer_up(x + dx, y + dy);
        wait(&mut rt);
        let resized = saved(&client, session)?;
        assert!(resized.dividers()[0].2 > ratio);
        assert_eq!(
            rt.state
                .home
                .tab_session()
                .and_then(|s| s.layout.as_deref()),
            Some(&resized)
        );
        action(&mut rt, "Join all chats")?;
        let joined = saved(&client, session)?;
        assert_eq!(joined.panes.len(), 1);
        assert_eq!(joined.panes[0].tabs, vec![first, second]);
        assert!(rt.find(&grip).is_none());
        assert_eq!(
            rt.state.home.chat_key().ok_or("lost focus")?.terminal,
            second
        );
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_mixed_layout_moves_the_running_shell_between_the_drawer_and_the_chat() -> Result {
    use rune::{Key, KeyEvent, Mods};
    let project = crate::features::palette::TestProject::new("mixed-pane", &["project.txt"])?;
    let (
        Setup {
            mut rt,
            first,
            session,
            ..
        },
        client,
    ) = setup_with_client(&project.0)?;
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    press(&mut rt, "Show side panel");
    press(&mut rt, "Terminal");
    press(&mut rt, "add-terminal");
    super::split::wait(&mut rt, "terminal-running");
    super::split::write(&mut rt, "terminal-command", "marker=still_running");
    press(&mut rt, "Hide side panel");
    action_on(&mut rt, 0, "Split right")?;
    super::split::wait(&mut rt, "terminal-running");
    assert_eq!(rt.state.home.chat_key().ok_or("lost chat")?.terminal, first);
    assert_eq!(saved(&client, session)?.panes.len(), 2);
    rt.update(|s, _| s.home.chat.restore_draft("unsent".into()));
    press(&mut rt, "terminal-command");
    rt.key(KeyEvent {
        key: Key::Text("echo $marker > proof".into()),
        mods: Mods::NONE,
    });
    rt.frame(0.016);
    for button in ["Show side panel", "Hide side panel"] {
        press(&mut rt, button);
        super::split::wait(&mut rt, "terminal-running");
        assert_eq!(rt.state.home.terminal_views, 1);
        assert_eq!(rt.state.home.split_views, 0);
    }
    press(&mut rt, "terminal-command");
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::NONE,
    });
    let start = Instant::now();
    while !super::split::written(&project.0, "proof") {
        assert!(start.elapsed() < DEADLINE);
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.016);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        std::fs::read_to_string(project.0.join("proof"))?,
        "still_running\n"
    );
    assert_eq!(rt.state.home.chat.draft_text(), "unsent");
    action_on(&mut rt, 0, "Join all tabs")?;
    assert_eq!(saved(&client, session)?.panes.len(), 1);
    assert_eq!(rt.state.home.terminal_views, 0);
    Ok(())
}
