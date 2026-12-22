use super::*;
use crate::{runtime::bridge::Bridge, shell::commands, State};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

fn palette(rt: &mut Runtime<State>) {
    rt.update(commands::open_palette);
    rt.frame(0.);
    rt.update(|s, _| {
        s.palette.query.replace_text("Toggle dark mode");
        s.palette.reset_selection();
    });
    rt.frame(0.02);
}

fn wait(rt: &mut Runtime<State>, ready: impl Fn(&State) -> bool) {
    let started = Instant::now();
    loop {
        rt.update(|s, tx| {
            s.home.bridge.poll(&mut s.home.chat, None, true);
            s.home.display.sync(
                s.home.bridge.appearance(),
                s.home
                    .bridge
                    .read_only()
                    .then_some(crate::runtime::connection::offline_theme),
                None,
                tx,
            );
        });
        rt.frame(0.02);
        if ready(&rt.state) {
            break;
        }
        assert!(
            started.elapsed() < SETTLE_TIMEOUT,
            "appearance update timed out"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn palette_switches_from_system_and_persists_only_appearance(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = TestProfile::create()?;
    let mut expected = Settings {
        appearance: AppearanceMode::System,
        ..Settings::default()
    };
    expected.interface_font.family = Some("Mono".into());
    let path = settings_file_in(&dir.0);
    let bytes = serde_json::to_vec(&expected)?;
    fs::write(&path, &bytes)?;
    let connection = connect_in(&dir.0)?.ok_or("busy")?;
    let mut state = State::default();
    state.home.bridge = Bridge::for_connection(connection)?;
    let mut rt = Runtime::new(state, crate::view, crate::WINDOW, Env::new(true, 1.));
    rt.frame(0.);
    wait(&mut rt, |s| {
        s.home.bridge.connected() && s.home.bridge.appearance().is_some()
    });
    assert_eq!(fs::read(&path)?, bytes);
    for mode in [AppearanceMode::Light, AppearanceMode::Dark] {
        let before = rt
            .state
            .home
            .bridge
            .appearance()
            .cloned()
            .ok_or("no appearance")?;
        rt.update(|_, tx| tx.focus("Open settings", true));
        rt.frame(0.);
        palette(&mut rt);
        assert!(rt.find("palette-group-Workspace").is_some());
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        rt.frame(0.02);
        assert!(
            !rt.state.palette.open,
            "target {mode:?}, focus {:?}",
            crate::test_support::focused(&rt)
        );
        assert_eq!(
            crate::test_support::focused(&rt).as_deref(),
            Some("Open settings")
        );
        wait(&mut rt, |s| {
            s.home
                .bridge
                .appearance()
                .is_some_and(|source| !Arc::ptr_eq(source, &before))
        });
        expected.appearance = mode;
        assert_eq!(
            rt.state.home.bridge.appearance().map(AsRef::as_ref),
            Some(&crate::ui::theme::Source::read(&expected))
        );
    }
    drop(rt);
    dir.wait_for_shutdown()?;
    assert_eq!(read_settings(&dir.0)?, expected);
    Ok(())
}

#[test]
fn offline_palette_does_not_offer_a_settings_write() {
    let mut rt = Runtime::new(
        State::default(),
        crate::view,
        crate::WINDOW,
        Env::new(false, 1.),
    );
    rt.frame(0.);
    palette(&mut rt);
    assert!(rt.find("palette-empty").is_some());
}

#[test]
fn failed_theme_write_is_visible_and_a_new_save_clears_the_warning(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = TestProfile::create()?;
    let connection = connect_in(&dir.0)?.ok_or("busy")?;
    let path = settings_file_in(&dir.0);
    fs::create_dir(&path)?;
    let mut state = State::default();
    state.home.bridge = Bridge::for_connection(connection)?;
    let mut rt = Runtime::new(state, crate::view, crate::WINDOW, Env::new(false, 1.));
    rt.frame(0.);
    wait(&mut rt, |s| {
        s.home.bridge.connected() && s.home.bridge.appearance().is_some()
    });
    rt.update(|s, _| s.home.bridge.toggle_appearance(false));
    wait(&mut rt, |s| s.home.bridge.save_error().is_some());
    assert!(rt.find("workspace-warning").is_some());
    fs::remove_dir(&path)?;
    rt.update(|s, _| s.home.bridge.toggle_appearance(false));
    wait(&mut rt, |s| s.home.bridge.save_error().is_none());
    drop(rt);
    dir.wait_for_shutdown()?;
    assert!(path.is_file());
    Ok(())
}
