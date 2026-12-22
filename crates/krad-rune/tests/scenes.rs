mod common;
use common::{press, scene, FRAME};
use krad_rune::testing::{on_key, Page, State};
use rune::{Key, KeyEvent, Runtime};

#[test]
fn motion_rows_move_independently_and_play_all_resets_a_partial_run() {
    let mut rt = scene(Page::Motion);
    let x = |rt: &Runtime<State>, key: &str| {
        rt.presented(key).map_or(f32::NAN, |(bounds, _)| bounds[0])
    };
    assert!((x(&rt, "instant") - 588.).abs() < 1.);
    press(&mut rt, "Pointer-tied: drag follow, list highlight");
    for _ in 0..60 {
        rt.frame(FRAME);
    }
    assert!((x(&rt, "instant") - 796.).abs() < 1.);
    assert!((x(&rt, "glide") - 588.).abs() < 1.);
    press(&mut rt, "play-all");
    for _ in 0..60 {
        rt.frame(FRAME);
    }
    assert!((x(&rt, "instant") - 588.).abs() < 1.);
    press(&mut rt, "play-all");
    for _ in 0..90 {
        rt.frame(FRAME);
    }
    assert!((x(&rt, "drift") - 796.).abs() < 1.);
}

#[test]
fn shared_navigation_changes_views_and_reopens_the_inbox() {
    let mut rt = scene(Page::Review);
    press(&mut rt, "Notes");
    assert_eq!(rt.state.scene_page(), Page::Notes);
    rt.state.close_attention();
    press(&mut rt, "Attention");
    assert_eq!(rt.state.scene_page(), Page::Attention);
    assert!(!rt.state.attention_closed());
}

#[test]
fn every_scene_can_replace_the_current_tree() {
    let mut rt = scene(Page::Session);
    for (number, page) in (1_u8..).zip([
        Page::Session,
        Page::Motion,
        Page::Attention,
        Page::Review,
        Page::Variants,
        Page::Kraddie,
        Page::Automations,
        Page::Editor,
        Page::Notes,
        Page::Settings,
        Page::NewChat,
    ]) {
        rt.update(|s, tx| {
            let event = KeyEvent {
                key: Key::Function(number),
                mods: rune::Mods::default(),
            };
            assert!(on_key(s, &event, tx));
        });
        rt.frame(FRAME);
        rt.frame(FRAME);
        assert_eq!(rt.state.scene_page(), page);
    }
}

#[test]
fn settings_returns_to_the_invoking_view() {
    let mut rt = scene(Page::Review);
    rt.update(|s, _| s.open(Page::Settings));
    rt.frame(FRAME);
    press(&mut rt, "back-to-app");
    assert_eq!(rt.state.scene_page(), Page::Review);
}

#[test]
fn reduced_motion_skips_travel() {
    let mut rt = scene(Page::Motion);
    rt.set_system_reduced_motion(true);
    rt.frame(FRAME);
    press(&mut rt, "play-all");
    assert!(rt
        .presented("drift")
        .is_some_and(|(bounds, _)| (bounds[0] - 796.).abs() < 1.));
}

#[test]
fn session_rail_reflows_the_chat_and_keeps_the_diff_in_place() {
    let mut rt = scene(Page::Session);
    let bounds = |rt: &Runtime<State>| rt.presented("session-chat").map(|(b, _)| [b[0], b[2]]);
    assert_eq!(bounds(&rt), Some([8., 816.]));
    press(&mut rt, "Toggle sidebar");
    for _ in 0..45 {
        rt.frame(FRAME);
    }
    assert_eq!(bounds(&rt), Some([248., 576.]));
    press(&mut rt, "Toggle sidebar");
    for _ in 0..45 {
        rt.frame(FRAME);
    }
    assert_eq!(bounds(&rt), Some([8., 816.]));
}

#[test]
fn titlebars_follow_native_window_controls() {
    const LIGHTS: f32 = 72.;
    for page in [Page::Session, Page::NewChat, Page::Review] {
        let mut rt = scene(page);
        rt.set_chrome_insets(rune::ChromeInsets::new(LIGHTS, 0., 44.));
        for _ in 0..40 {
            rt.frame(FRAME);
        }
        assert!(
            rt.presented("Toggle sidebar")
                .is_some_and(|(b, _)| b[0] >= LIGHTS + 8.),
            "{page:?}"
        );
        if page == Page::Session {
            assert!(rt
                .presented("active-session")
                .is_some_and(|(b, _)| (b[0] - 120. - LIGHTS).abs() < 1.));
        }
        rt.set_chrome_insets(rune::ChromeInsets::default());
        for _ in 0..40 {
            rt.frame(FRAME);
        }
        assert!(rt
            .presented("Toggle sidebar")
            .is_some_and(|(b, _)| (b[0] - 8.).abs() < 1.));
    }
}
