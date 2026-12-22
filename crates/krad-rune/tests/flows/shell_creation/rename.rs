use super::*;
use crate::test_support::press;
use rune::{Key, KeyEvent, Mods};

const TITLE: &str = "Review notes";

fn rename(rt: &mut Runtime<State>) -> Result<(), Box<dyn std::error::Error>> {
    rt.frame(0.);
    let (x, y) = rt
        .find(&crate::test_support::tab_key(rt, 0))
        .ok_or("missing tab")?;
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(0.);
    press(rt, "Rename tab");
    rt.key(KeyEvent {
        key: Key::Text(TITLE.into()),
        mods: Mods::default(),
    });
    rt.frame(0.);
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    rt.frame(0.);
    assert!(rt.state.home.rename.pending());
    assert_ne!(
        rt.state.home.tab_session().ok_or("missing session")?.panes[0].title,
        TITLE
    );
    let started = Instant::now();
    while rt.state.home.rename.pending() {
        assert!(started.elapsed() < DEADLINE);
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.01);
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

#[test]
fn tab_menu_renames_only_the_target_after_runtime_confirmation(
) -> Result<(), Box<dyn std::error::Error>> {
    let Setup {
        mut rt,
        first,
        session,
        ..
    } = setup()?;
    let original = rt
        .state
        .home
        .tab_session()
        .ok_or("missing session")?
        .title
        .clone();
    rename(&mut rt)?;
    let saved = rt.state.home.tab_session().ok_or("session lost")?;
    assert_eq!(saved.id, Some(session));
    assert_eq!(saved.title, original);
    assert_eq!(saved.panes[0].id, first);
    assert!(rt.find("rename-error").is_none());
    assert_eq!(saved.panes[0].title, TITLE);
    assert_eq!(saved.detail, TITLE);
    assert!(rt.find("session-name").is_none());
    Ok(())
}

#[test]
fn tab_menu_refuses_stale_names_and_keeps_the_input() -> Result<(), Box<dyn std::error::Error>> {
    let Setup { mut rt, index, .. } = setup()?;
    if let Load::Ready(profile) = &mut rt.state.home.profile {
        profile.environments[0].groups[0].sessions[index].panes[0].title = "Out of date".into();
    }
    rename(&mut rt)?;
    assert!(rt.find("rename-error").is_some());
    assert!(rt.find("session-name").is_some());
    assert_eq!(
        rt.state.home.tab_session().ok_or("session lost")?.panes[0].title,
        "Out of date"
    );
    Ok(())
}
