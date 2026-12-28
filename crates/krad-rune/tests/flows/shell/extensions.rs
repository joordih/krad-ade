use super::*;
use krad_extensions::api::view::Tone;
use serde_json::json;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const WIDE: (f32, f32) = (1400., 900.);
const NARROW: (f32, f32) = (700., 900.);
const BUTTON: &str = "extension-presence-toggle";
const PLAYER: &str = "extension-presence-player";
const POPOVER: &str = "extension-popover";
const SEEK: &str = "extension-view-seek";
const STEP: f64 = 1. / 60.;

thread_local! {
    static BUILDS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn counted(state: &crate::State, cx: &mut rune::Cx<crate::State>) -> rune::El {
    BUILDS.set(BUILDS.get() + 1);
    crate::view(state, cx)
}

fn builds(rt: &mut Runtime<crate::State>, change: impl FnOnce(&mut Runtime<crate::State>)) -> u32 {
    let before = BUILDS.get();
    change(rt);
    rt.frame(STEP);
    BUILDS.get() - before
}

fn state() -> Result<crate::State, serde_json::Error> {
    let mut state = crate::State::default();
    state.home.profile = Load::Ready(Profile {
        environments: vec![Environment {
            name: "Workspace".into(),
            id: "main".into(),
            local: true,
            groups: vec![Group {
                name: "krad".into(),
                ..Group::default()
            }],
            ..Environment::default()
        }],
        ..Profile::default()
    });
    state.home.extensions.sample(serde_json::from_value(json!({
        "id": "presence",
        "name": "Presence",
        "version": "0.1.0",
        "api": "1.2",
        "program": {"placement": "app", "runtime": "node", "args": ["main.js"]},
        "contributes": {
            "command": [{"id": "toggle", "title": "Presence: Pause\u{202e}"}],
            "titlebar_item": [{
                "id": "toggle",
                "title": "Presence",
                "icon": "plug",
                "side": "right",
                "command": "toggle"
            }, {
                "id": "player",
                "title": "Player",
                "icon": "play",
                "side": "right",
                "view": "player"
            }],
            "keybinding": [{
                "command": "toggle",
                "macos": "ctrl-alt-cmd-n",
                "linux": "ctrl-alt-p",
                "windows": "ctrl-alt-p"
            }],
            "view": [{
                "id": "player", "title": "Player", "zone": "popover", "icon": "play"
            }]
        }
    }))?);
    Ok(state)
}

fn scene(size: (f32, f32)) -> Result<Runtime<crate::State>, serde_json::Error> {
    let env = Env {
        system_dark: true,
        scale: 1.,
    };
    let mut rt = Runtime::new(state()?, counted, size, env);
    rt.set_strict_keys(true);
    rt.frame(0.);
    Ok(rt)
}

#[test]
fn an_extension_button_runs_its_command_and_leaves_a_narrow_window() -> TestResult {
    let mut rt = scene(WIDE)?;
    press(&mut rt, BUTTON);
    let id = "presence".parse()?;
    let status = rt.state.home.extensions.status(&id);
    assert_eq!(status.activities.len(), 1, "its program was asked for");
    let narrow = scene(NARROW)?;
    assert!(narrow.find(BUTTON).is_none());
    Ok(())
}

#[test]
fn extension_commands_are_in_the_palette_as_plain_text() -> TestResult {
    let mut home = state()?.home;
    let mut palette = crate::features::palette::Model::default();
    home.extension_controls(&mut palette);
    let command = home.extension_commands.first().ok_or("no command")?;
    assert_eq!(command.extension, "Presence");
    home.run_palette_extension(0);
    let status = home.extensions.status(&"presence".parse()?);
    assert_eq!(status.activities.len(), 1);
    Ok(())
}

#[test]
fn a_message_from_an_extension_is_shown_until_it_is_dismissed() -> TestResult {
    let mut rt = scene(WIDE)?;
    let now = std::time::Instant::now();
    rt.update(|s, _| {
        let toasts = &mut s.home.extension_toasts;
        toasts.show("Presence", Tone::Info, "Presence: paused", now);
    });
    rt.frame(STEP);
    assert!(rt.find("extension-toast-1").is_some());
    assert_eq!(rt.state.home.extension_toasts.messages(), ["paused"]);
    press(&mut rt, "dismiss");
    let left = rt.state.home.extension_toasts.messages();
    assert_eq!(left, Vec::<&str>::new());
    Ok(())
}

fn with_player(size: (f32, f32)) -> Result<Runtime<crate::State>, Box<dyn std::error::Error>> {
    let mut rt = scene(size)?;
    let root = serde_json::from_value(json!({
        "key": "root", "type": "flex", "direction": "column", "style": {"width": {"fixed": 300}},
        "children": [
            {"key": "title", "type": "text", "text": "Night Drive"},
            {
                "key": "seek", "type": "slider", "action": "seek", "value": 50.0, "max": 200.0,
                "format": "duration", "labels": "elapsed_remaining", "advancing": {"rate": 1.0}
            },
            {"key": "next", "type": "button", "action": "next", "label": "Next"}
        ]
    }))?;
    rt.update(|s, _| s.home.extensions.sample_view(root));
    rt.frame(STEP);
    rt.frame(STEP);
    Ok(rt)
}

#[test]
fn a_popover_opens_from_its_button_and_closes_with_escape_or_a_press_outside() -> TestResult {
    let mut rt = scene(WIDE)?;
    press(&mut rt, PLAYER);
    rt.frame(STEP);
    assert!(rt.find(POPOVER).is_some());
    press(&mut rt, "extension-popover-backdrop");
    assert!(rt.state.home.extensions.popover().is_none());
    let mut rt = with_player(WIDE)?;
    rt.update(|_, tx| tx.focus(POPOVER, false));
    rt.frame(STEP);
    rt.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    rt.frame(STEP);
    assert!(rt.state.home.extensions.popover().is_none());
    Ok(())
}

#[test]
fn a_popover_stays_inside_the_window_without_its_button() -> TestResult {
    let rt = with_player(NARROW)?;
    assert!(rt.find(PLAYER).is_none());
    let mut elements = rt.elements().into_iter();
    let popover = elements.find(|element| element.key.as_deref() == Some(POPOVER));
    let [x, y, width, height] = popover.ok_or("no popover")?.rect;
    assert!(x >= 0. && y >= 0. && x + width <= NARROW.0 && y + height <= NARROW.1);
    Ok(())
}

#[test]
fn a_moving_slider_never_builds_the_window_again() -> TestResult {
    let mut rt = with_player(WIDE)?;
    rt.check_live_only(false);
    let key = "seek".parse()?;
    let moved = builds(&mut rt, |rt| {
        rt.update(|s, tx| {
            let input = crate::features::extension_view::SlideInput::Press(0.5);
            s.home.slide_extension(&key, input, tx);
        });
    });
    assert_eq!(moved, 0);
    assert!(rt.find(SEEK).is_some());
    Ok(())
}

#[test]
fn a_shortcut_of_an_extension_runs_its_command() -> TestResult {
    let mut rt = scene(WIDE)?;
    rt.set_key_platform(rune::KeyPlatform::Mac);
    let id = "presence".parse()?;
    let mut typed = |ctrl: bool, alt: bool| {
        let event = rune::KeyEvent {
            key: rune::Key::Command('n'),
            mods: rune::Mods {
                cmd: true,
                ctrl,
                alt,
                ..rune::Mods::default()
            },
        };
        rt.update(|s, tx| assert!(crate::on_key(s, &event, tx)));
        rt.frame(STEP);
        rt.state.home.extensions.status(&id).activities.len()
    };
    assert_eq!(typed(false, false), 0, "the app keeps its own shortcut");
    assert_eq!(typed(true, true), 1);
    Ok(())
}
