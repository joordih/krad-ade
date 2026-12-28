use super::*;
use crate::features::editor::UtilityTab;
use crate::features::session::header::tests::pane;
use crate::runtime::extensions::{Dock, Host};
use crate::runtime::profile::Session;
use krad_domain::{NodeKind, SessionId};
use krad_extensions::api::view::Tone;
use serde_json::json;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const WIDE: (f32, f32) = (1400., 900.);
const NARROW: (f32, f32) = (700., 900.);
const BUTTON: &str = "extension-presence-toggle";
const PLAYER: &str = "extension-presence-player";
const POPOVER: &str = "extension-popover";
const SEEK: &str = "extension-view-1-seek";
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
                root: std::env::temp_dir().join("krad"),
                sessions: vec![Session {
                    id: Some(SessionId(1)),
                    title: "Runtime".into(),
                    panes: vec![pane(11, "Chat", NodeKind::Chat)],
                    ..Session::default()
                }],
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
            "menu": [{"command": "toggle", "target": "file", "files": ["Dockerfile.*"]}],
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
    rt.set_system_reduced_motion(true);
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
    rt.update(|s, _| s.home.extensions.sample_view(root, None));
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
            if let Some(id) = s.home.extensions.shown_popover() {
                s.home.slide_extension(id, &key, input, tx);
            }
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

fn with_containers(
    zone: &str,
    dock: Dock,
) -> Result<Runtime<crate::State>, Box<dyn std::error::Error>> {
    let mut rt = scene(WIDE)?;
    let manifest = serde_json::from_value(json!({
        "id": "containers", "name": "Containers", "version": "0.1.0", "api": "1.2",
        "program": {"placement": "app", "runtime": "node", "args": ["main.js"]},
        "contributes": {"view": [{
            "id": "containers", "title": "Containers", "zone": zone, "icon": "layers"
        }]}
    }))?;
    let root = serde_json::from_value(json!({
        "key": "tree", "type": "tree", "items": [{
            "key": "web", "label": "web",
            "menu": [{"action": "remove", "label": "Remove", "tone": "error"}]
        }]
    }))?;
    rt.update(|s, _| {
        *s.home.extensions = Host::default();
        s.home.extensions.sample(manifest);
        s.home.extensions.sample_view(root, None);
        let offered = s.home.extensions.dock_items(Dock::Utilities);
        s.home.editor.offer_extensions(offered);
        s.home.show_extension_dock(dock);
    });
    rt.frame(STEP);
    rt.frame(STEP);
    Ok(rt)
}

#[test]
fn a_sidebar_view_fills_the_page_and_its_rows_carry_a_menu() -> TestResult {
    const MENU: &str = "extension-item-menu";
    const ROW: &str = "sidebar-extension-containers-containers";
    let mut rt = with_containers("sidebar", Dock::Sidebar)?;
    assert!(rt.find(ROW).is_some());
    assert!(rt.find(MENU).is_none());
    press(&mut rt, "extension-view-1-tree-web-more");
    assert!(rt.find("extension-item-menu-remove").is_some());
    press(&mut rt, "extension-item-menu-backdrop");
    assert!(rt.find(MENU).is_none());
    let mut elements = rt.elements().into_iter();
    let page = elements.find(|element| element.key.as_deref() == Some("extension-page"));
    let [x, y, width, height] = page.ok_or("no page")?.rect;
    assert!(x > 0. && x + width <= WIDE.0 && y + height <= WIDE.1);
    Ok(())
}

#[test]
fn a_sidebar_row_opens_its_page_through_the_poll() -> TestResult {
    let mut rt = with_containers("sidebar", Dock::Sidebar)?;
    rt.update(|s, _| {
        s.home.bridge.profile_dir = Some(std::env::temp_dir().join("krad-none"));
        s.home.navigate(crate::Page::Session);
    });
    let poll = |rt: &mut Runtime<crate::State>| {
        rt.update(|s, tx| {
            s.home.poll_extension_programs(&[], tx);
        });
        rt.frame(STEP);
    };
    poll(&mut rt);
    let docked = |rt: &Runtime<crate::State>| {
        let extensions = &rt.state.home.extensions;
        extensions.docked_view(Dock::Sidebar).is_some()
    };
    assert!(!docked(&rt), "leaving the page hides its view");
    press(&mut rt, "sidebar-extension-containers-containers");
    for _ in 0..2 {
        poll(&mut rt);
        assert_eq!(rt.state.home.page, crate::Page::Extension);
        assert!(docked(&rt));
    }
    Ok(())
}

#[test]
fn a_side_panel_view_has_a_tab_that_closes_it() -> TestResult {
    const CHIP: &str = "side-extension";
    const ROW: &str = "extension-view-1-tree-web-more";
    let mut rt = with_containers("side_panel", Dock::SidePanel)?;
    assert!(rt.find(CHIP).is_some());
    assert!(rt.find(ROW).is_some());
    rt.update(|s, _| s.home.detail.show_agents());
    rt.frame(STEP);
    assert!(rt.find(CHIP).is_some(), "another tab keeps it open");
    assert!(rt.find(ROW).is_none());
    press(&mut rt, CHIP);
    assert!(rt.find(ROW).is_some());
    press(&mut rt, "close-side-extension");
    assert!(rt.find(CHIP).is_none());
    assert!(rt.find(ROW).is_none());
    Ok(())
}

#[test]
fn a_utilities_view_is_a_tab_of_the_editor() -> TestResult {
    const TAB: &str = "editor-util-extension-containers-containers";
    const ROW: &str = "extension-view-1-tree-web-more";
    let mut rt = with_containers("utilities", Dock::Utilities)?;
    assert!(rt.find(TAB).is_some());
    assert!(rt.find(ROW).is_some());
    press(&mut rt, "editor-util-problems");
    assert!(rt.find(ROW).is_none());
    rt.update(|s, _| {
        s.home.show_extension_dock(Dock::Utilities);
        s.home.extensions.hide_docked(Dock::Utilities);
        let offered = s.home.extensions.dock_items(Dock::Utilities);
        s.home.editor.offer_extensions(offered);
    });
    rt.frame(STEP);
    assert!(rt.find(TAB).is_some(), "it can be opened again");
    assert_eq!(rt.state.home.editor.utility_tab, UtilityTab::Terminal);
    Ok(())
}

#[test]
fn a_file_offers_the_commands_that_take_it() -> TestResult {
    const MENU: &str = "extension-file-menu";
    let mut rt = scene(WIDE)?;
    let open = |rt: &mut Runtime<crate::State>, name: &str| {
        let path = std::path::Path::new("/code/api").join(name);
        rt.update(|s, _| s.home.open_file_menu(path, false, (200., 200.)));
        rt.frame(STEP);
    };
    open(&mut rt, "main.rs");
    assert!(rt.find(MENU).is_none());
    open(&mut rt, "Dockerfile.web");
    assert!(rt.find(MENU).is_some());
    press(&mut rt, "extension-menu-0");
    assert!(rt.find(MENU).is_none());
    let status = rt.state.home.extensions.status(&"presence".parse()?);
    assert_eq!(status.activities.len(), 1, "its program was asked for");
    Ok(())
}
