use crate::{
    features::session::header::tests::session,
    runtime::profile::{Environment, Group, Profile},
    shell::{Load, Menu},
    test_support::press,
    Page, State,
};
use rune::{Env, Key, KeyEvent, KeyPlatform, Mods, Runtime};

const COMMAND: Mods = Mods {
    cmd: true,
    ctrl: false,
    logo: false,
    shift: false,
    alt: false,
};
const CONTROL: Mods = Mods {
    cmd: false,
    ctrl: true,
    ..COMMAND
};
const ALT: Mods = Mods {
    cmd: false,
    alt: true,
    ..COMMAND
};

fn scene(width: f32) -> Runtime<State> {
    let mut state = State::default();
    let mut selected = session();
    selected.id = Some(krad_domain::SessionId(1));
    state.home.profile = Load::Ready(Profile {
        environments: vec![Environment {
            local: true,
            groups: vec![Group {
                sessions: vec![selected],
                root: std::env::temp_dir(),
                ..Group::default()
            }],
            ..Environment::default()
        }],
        ..Profile::default()
    });
    state.home.open_in_group(0, 0);
    let mut rt = Runtime::new(
        state,
        crate::view,
        (width, 850.),
        Env {
            scale: 1.,
            system_dark: true,
        },
    );
    rt.set_strict_keys(true);
    rt.set_key_platform(KeyPlatform::Mac);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    rt.frame(1. / 60.);
    assert!(
        (rt.state.home.window_width - width).abs() < 0.5,
        "actual width {} expected {width}",
        rt.state.home.window_width
    );
    rt.frame(0.);
    rt
}

fn send(rt: &mut Runtime<State>, c: char, mods: Mods) -> bool {
    let key = if mods.cmd || mods.ctrl {
        Key::Command(c)
    } else {
        Key::Text(c.to_string())
    };
    let mut handled = false;
    rt.update(|s, tx| handled = crate::on_key(s, &KeyEvent { key, mods }, tx));
    rt.frame(0.);
    handled
}

#[test]
fn closing_and_numbering_use_open_tabs_and_preserve_hidden_chats() {
    let mut rt = scene(1440.);
    assert!(send(&mut rt, 'w', COMMAND));
    assert!(rt.find(&crate::test_support::tab_key(&rt, 1)).is_none());
    assert_eq!(rt.state.home.detail.active(&session()), Some(2));
    assert!(send(&mut rt, '1', COMMAND));
    assert_eq!(rt.state.home.detail.active(&session()), Some(2));
    assert!(!send(&mut rt, '2', COMMAND));
    assert!(!send(
        &mut rt,
        'w',
        Mods {
            shift: true,
            ..COMMAND
        }
    ));
    assert!(send(
        &mut rt,
        'w',
        Mods {
            alt: true,
            ..COMMAND
        }
    ));
    assert_eq!(rt.state.home.page, Page::NewChat);
    rt.update(|s, _| s.home.open_in_group(0, 0));
    rt.frame(0.);
    assert!(rt.find(&crate::test_support::tab_key(&rt, 2)).is_some());
    assert!(rt.find(&crate::test_support::tab_key(&rt, 1)).is_none());
    assert!(rt.find(&crate::test_support::tab_key(&rt, 0)).is_none());
    press(&mut rt, "Chat tabs");
    press(&mut rt, "choose-pane-1");
    assert!(rt.find(&crate::test_support::tab_key(&rt, 1)).is_some());
}

#[test]
fn side_panel_shortcut_uses_the_rendered_width_and_preserves_the_tab() {
    for width in [780., 1440.] {
        let mut rt = scene(width);
        let combo = Mods {
            alt: true,
            ..COMMAND
        };
        assert!(send(&mut rt, 'b', combo));
        assert!(rt.find("session-side").is_some());
        assert_eq!(rt.find("session-chat").is_some(), width > 1000.);
        press(&mut rt, "Terminal");
        assert!(send(&mut rt, 'b', combo));
        assert!(rt.find("session-chat").is_some());
        assert!(rt.find("terminal-content").is_none());
        assert!(send(&mut rt, 'b', combo));
        assert!(rt.find("terminal-content").is_some());
    }
}

#[test]
fn sidebar_shortcut_folds_or_opens_the_project_menu_and_skips_tab_commands() {
    let (platform, key, combo, close) = if cfg!(target_os = "macos") {
        let combo = Mods {
            ctrl: true,
            ..COMMAND
        };
        (KeyPlatform::Mac, 's', combo, COMMAND)
    } else {
        let combo = Mods {
            shift: true,
            ..CONTROL
        };
        (KeyPlatform::Linux, 'b', combo, CONTROL)
    };
    let scene = |width| {
        let mut rt = scene(width);
        rt.set_key_platform(platform);
        rt
    };
    let mut rt = scene(1440.);
    assert!(send(&mut rt, key, combo));
    assert!(rt.state.home.collapsed);
    assert!(send(&mut rt, key, combo));
    assert!(!rt.state.home.collapsed);
    let mut rt = scene(780.);
    assert!(send(&mut rt, key, combo));
    assert!(rt.state.home.collapsed);
    assert!(rt.state.home.menu == Menu::Closed);
    let mut rt = scene(680.);
    assert!(send(&mut rt, key, combo));
    assert!(rt.state.home.menu == Menu::Projects);
    assert!(!send(&mut rt, 'w', close));
    assert!(rt.state.home.detail.hidden.is_empty());
    assert!(send(&mut rt, key, combo));
    assert!(rt.state.home.menu == Menu::Closed);
}

#[test]
fn linux_tab_selection_and_close_leave_terminal_editing_alone() {
    let mut rt = scene(1440.);
    rt.set_key_platform(KeyPlatform::Linux);
    assert!(send(&mut rt, '2', ALT));
    assert_eq!(rt.state.home.detail.active(&session()), Some(2));
    assert!(send(&mut rt, 'w', CONTROL));
    assert_eq!(rt.state.home.detail.active(&session()), Some(1));
    assert!(!send(&mut rt, 't', CONTROL));
    assert!(send(
        &mut rt,
        'b',
        Mods {
            shift: true,
            ..CONTROL
        }
    ));
    assert!(rt.state.home.collapsed);
    let mut rt = Runtime::new(
        rt.state,
        |_, _| {
            rune::el()
                .key(crate::features::session::terminal::INPUT_KEY)
                .focusable(true)
                .size(30., 30.)
        },
        (800., 600.),
        Env {
            scale: 1.,
            system_dark: true,
        },
    );
    rt.set_key_platform(KeyPlatform::Linux);
    rt.frame(0.);
    rt.update(|_, tx| tx.focus(crate::features::session::terminal::INPUT_KEY, false));
    rt.frame(0.);
    assert!(!send(&mut rt, 'w', CONTROL));
    assert_eq!(rt.state.home.detail.active(&session()), Some(1));
}

#[test]
fn palette_controls_follow_the_current_session_and_open_the_same_panel() {
    let mut rt = scene(1440.);
    let choose = |rt: &mut Runtime<State>, query: &str| {
        rt.update(crate::shell::commands::open_palette);
        rt.frame(0.);
        rt.update(|s, _| {
            s.palette.query.replace_text(query);
            s.palette.reset_selection();
        });
        rt.frame(0.02);
        assert!(rt.find("palette-group-Workspace").is_some());
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        rt.frame(0.02);
        assert!(!rt.state.palette.open);
    };
    choose(&mut rt, "Toggle side panel");
    assert!(rt.find("session-side").is_some());
    choose(&mut rt, "Close tab");
    assert!(rt.find(&crate::test_support::tab_key(&rt, 1)).is_none());
    choose(&mut rt, "Close all tabs");
    assert_eq!(rt.state.home.page, Page::NewChat);
    rt.update(crate::shell::commands::open_palette);
    rt.update(|s, _| {
        s.palette.query.replace_text("Toggle side panel");
        s.palette.reset_selection();
    });
    rt.frame(0.02);
    assert!(rt.find("palette-empty").is_some());
}

fn context(rt: &mut Runtime<State>, index: usize) {
    let point = rt.find(&crate::test_support::tab_key(rt, index));
    assert!(point.is_some());
    let (x, y) = point.unwrap_or_default();
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(0.);
    assert!(rt.find("tab-menu").is_some());
}

#[test]
fn tab_menu_uses_clicked_tab_and_leaves_hidden_tabs_recoverable() {
    let mut rt = scene(1440.);
    context(&mut rt, 2);
    assert_eq!(rt.state.home.detail.active(&session()), Some(1));
    assert!(rt.find("Rename tab").is_none());
    assert!(rt.find("Close tabs to the right").is_none());
    press(&mut rt, "Close other tabs");
    assert_eq!(rt.state.home.detail.active(&session()), Some(2));
    assert!(rt.find(&crate::test_support::tab_key(&rt, 1)).is_none());
    assert!(rt.find(&crate::test_support::tab_key(&rt, 0)).is_none());
    context(&mut rt, 2);
    assert!(rt.find("Close other tabs").is_none());
    assert!(rt.find("Close tabs to the left").is_none());
    rt.pointer_down(600., 500.);
    rt.pointer_up(600., 500.);
    rt.frame(0.);
    assert!(rt.find("tab-menu").is_none());
    press(&mut rt, "Chat tabs");
    press(&mut rt, "choose-pane-1");
    assert_eq!(rt.state.home.detail.active(&session()), Some(1));
    assert!(rt.find(&crate::test_support::tab_key(&rt, 0)).is_none());
    assert!(rt.find(&crate::test_support::tab_key(&rt, 2)).is_some());
}

#[test]
fn tab_menu_directional_closes_keep_the_active_tab_when_possible() {
    let mut rt = scene(1440.);
    context(&mut rt, 1);
    assert!(rt.find("Close tabs to the left").is_none());
    assert!(rt.find(&crate::test_support::tab_key(&rt, 0)).is_none());
    assert!(rt.find(&crate::test_support::tab_key(&rt, 2)).is_some());
    assert_eq!(rt.state.home.detail.active(&session()), Some(1));
    context(&mut rt, 1);
    press(&mut rt, "Close tabs to the right");
    assert!(rt.find(&crate::test_support::tab_key(&rt, 2)).is_none());
    assert_eq!(rt.state.home.detail.active(&session()), Some(1));
    context(&mut rt, 1);
    press(&mut rt, "Close tab");
    assert_eq!(rt.state.home.page, Page::NewChat);
    let mut rt = scene(1440.);
    context(&mut rt, 2);
    press(&mut rt, "Close tabs to the left");
    assert!(rt.find(&crate::test_support::tab_key(&rt, 1)).is_none());
    assert_eq!(rt.state.home.detail.active(&session()), Some(2));
}

#[test]
fn tab_menu_escape_and_return_keep_keyboard_focus_in_the_strip() {
    use crate::test_support::{focused, key};
    let mut rt = scene(1440.);
    context(&mut rt, 2);
    assert_eq!(focused(&rt).as_deref(), Some("Close tab"));
    rt.update(|s, tx| {
        assert!(crate::on_key(
            s,
            &KeyEvent {
                key: Key::Escape,
                mods: Mods::default()
            },
            tx
        ));
    });
    rt.frame(0.);
    assert_eq!(
        focused(&rt).as_deref(),
        Some(crate::test_support::tab_key(&rt, 2).as_str())
    );
    assert_eq!(rt.state.home.detail.active(&session()), Some(1));
    context(&mut rt, 2);
    key(&mut rt, Key::Enter);
    assert!(rt.find(&crate::test_support::tab_key(&rt, 2)).is_none());
    assert_eq!(
        focused(&rt).as_deref(),
        Some(crate::test_support::tab_key(&rt, 1).as_str())
    );
    assert!(rt.find(&crate::test_support::tab_key(&rt, 0)).is_none());
    press(&mut rt, "Chat tabs");
    press(&mut rt, "choose-pane-2");
    context(&mut rt, 1);
    press(&mut rt, "Close all tabs");
    assert_eq!(rt.state.home.page, Page::NewChat);
}

#[test]
fn tab_menu_keyboard_invocation_anchors_at_the_focused_tab() {
    let mut rt = scene(1440.);
    let first = crate::test_support::tab_key(&rt, 1);
    rt.update(|_, tx| tx.focus(first, false));
    rt.frame(0.);
    rt.key(KeyEvent {
        key: Key::Function(10),
        mods: Mods {
            shift: true,
            ..Default::default()
        },
    });
    rt.frame(0.);
    rt.frame(0.);
    let tab = rt
        .presented(&crate::test_support::tab_key(&rt, 1))
        .map(|(bounds, _)| bounds[0]);
    let menu = rt.presented("tab-menu").map(|(bounds, _)| bounds[0]);
    assert!(tab.zip(menu).is_some_and(|(x, left)| (x - left).abs() < 1.));
}

#[test]
fn find_in_files_opens_the_editor_from_a_session() {
    let mut rt = scene(1440.);
    assert!(send(
        &mut rt,
        'f',
        Mods {
            shift: true,
            ..COMMAND
        }
    ));
    assert_eq!(rt.state.home.page, Page::Editor);
    assert!(rt.find("editor-search-input").is_some());
    rt.update(|s, _| s.home.navigate(Page::Session));
    rt.frame(0.);
    assert!(send(&mut rt, 'e', COMMAND));
    assert!(rt.find("editor-search-input").is_none());
}

#[test]
fn find_in_terminal_is_scoped_to_the_visible_shell() {
    let mut rt = scene(1440.);
    assert!(!send(&mut rt, 'f', COMMAND));
    press(&mut rt, "Show side panel");
    press(&mut rt, "Terminal");
    assert!(send(&mut rt, 'f', COMMAND));
    assert!(rt.find("terminal-query").is_some());
    press(&mut rt, "Close terminal search");
    assert!(rt.find("terminal-query").is_none());
    rt.set_key_platform(KeyPlatform::Linux);
    assert!(!send(&mut rt, 'f', CONTROL));
    assert!(send(
        &mut rt,
        'f',
        Mods {
            shift: true,
            ..CONTROL
        }
    ));
    assert!(rt.find("terminal-query").is_some());
    press(&mut rt, "Files changed");
    assert!(rt.find("terminal-query").is_none());
}

#[test]
fn krad_navigation_shortcuts_keep_the_open_palette_and_toggle_editor_utilities() {
    for (platform, primary, open) in [
        (KeyPlatform::Mac, COMMAND, 'o'),
        (KeyPlatform::Linux, CONTROL, 'n'),
    ] {
        let mut rt = scene(1440.);
        rt.set_key_platform(platform);
        let shift = Mods {
            shift: true,
            ..primary
        };
        let alt = Mods {
            alt: true,
            ..primary
        };
        assert!(send(&mut rt, open, shift));
        assert!(rt.state.palette.open);
        rt.update(|s, _| s.palette.query.replace_text("kept"));
        assert!(send(&mut rt, open, shift));
        assert_eq!(rt.state.palette.query.text, "kept");
        assert!(send(&mut rt, 'a', alt));
        assert!(!rt.state.palette.open);
        assert!(rt.state.home.menu == Menu::Attention);
        assert!(send(&mut rt, 'a', alt));
        assert!(send(&mut rt, 'e', alt));
        assert_eq!(rt.state.home.page, Page::Editor);
        assert!(!rt.state.home.editor.panel_hidden);
        assert!(send(&mut rt, 'e', shift));
        assert!(rt.state.home.editor.panel_hidden);
        assert!(send(&mut rt, 'e', shift));
        assert!(!rt.state.home.editor.panel_hidden);
        assert!(send(&mut rt, 'e', alt));
        assert_eq!(rt.state.home.page, Page::Session);
        assert!(send(&mut rt, 'j', shift));
        assert!(rt.state.home.menu == Menu::Attention);
    }
}

mod minimap;

#[test]
fn palette_and_settings_use_platform_chords_and_return_to_the_draft() {
    use crate::{features::palette::QUERY_KEY, test_support::focused};
    let shifted = Mods {
        shift: true,
        ..CONTROL
    };
    for (platform, primary, key, chord) in [
        (KeyPlatform::Mac, COMMAND, 'k', COMMAND),
        (KeyPlatform::Linux, CONTROL, 'p', shifted),
        (KeyPlatform::Windows, CONTROL, 'p', shifted),
    ] {
        let mut rt = scene(1440.);
        rt.set_key_platform(platform);
        rt.update(|s, tx| {
            s.home.navigate(Page::NewChat);
            s.home.start_chat.draft.replace_text("unsent");
            tx.focus("new-chat-draft", false);
        });
        rt.frame(0.);
        assert_eq!(focused(&rt).as_deref(), Some("new-chat-draft"));
        assert!(!send(&mut rt, 'k', CONTROL));
        assert!(!send(&mut rt, key, Mods { alt: true, ..chord }));
        assert!(!send(
            &mut rt,
            ',',
            Mods {
                alt: true,
                ..primary
            }
        ));
        assert!(send(&mut rt, key, chord));
        assert_eq!(focused(&rt).as_deref(), Some(QUERY_KEY));
        assert!(send(&mut rt, key, chord));
        assert_eq!(focused(&rt).as_deref(), Some("new-chat-draft"));
        for from_palette in [true, false] {
            if from_palette {
                assert!(send(&mut rt, key, chord));
            }
            assert!(send(&mut rt, ',', primary));
            assert!(!rt.state.palette.open);
            assert_eq!(rt.state.home.page, Page::Settings);
            rt.update(|s, tx| {
                assert!(crate::on_key(
                    s,
                    &KeyEvent {
                        key: Key::Escape,
                        mods: Mods::NONE
                    },
                    tx
                ));
            });
            rt.frame(0.);
            assert_eq!(rt.state.home.page, Page::NewChat);
            assert_eq!(focused(&rt).as_deref(), Some("new-chat-draft"));
            assert_eq!(rt.state.home.start_chat.draft.text, "unsent");
        }
    }
}
