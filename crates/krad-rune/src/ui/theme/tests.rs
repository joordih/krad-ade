use super::*;
use crate::ui::tokens::{ink, FG, PANEL};
use krad_domain::ThemeId;
use krad_palette::{DARK, LIGHT};
use rune::{col, el, Color, Env, Runtime};

const WINDOW: (f32, f32) = (600., 400.);
const SURFACE: &str = "sample-surface";
const FIRST: &str = "sample-row-0";
const DUSK: &str = "krad-dusk";

fn scene(s: &State, cx: &mut Cx<State>) -> El {
    s.home.display.view(cx, |cx| {
        background(cx).key("window").child(
            col()
                .w_full()
                .h_full()
                .key(SURFACE)
                .fill(ink(PANEL))
                .scroll(rune::ScrollSpec::default())
                .child(
                    col()
                        .w_full()
                        .growth(rune::GrowthSpec::default())
                        .virtual_rows(
                            1000,
                            24.,
                            |_: &State, i| format!("sample-row-{i}").into(),
                            |_: &State, _| el().w_full().h(24.).fill(ink(FG)),
                        ),
                ),
        )
    })
}

fn runtime() -> Runtime<State> {
    let mut rt = Runtime::new(State::default(), scene, WINDOW, Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt
}

fn show(rt: &mut Runtime<State>, settings: &Settings, name: &'static str) {
    let source = Arc::new(Source::read(settings));
    rt.update(move |s, tx| {
        assert!(s.home.display.apply(&source, Some(name), tx));
        assert!(!s.home.display.apply(&source, Some(name), tx));
    });
    settle(rt);
}

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..60 {
        rt.frame(1. / 60.);
    }
}

fn fill(rt: &Runtime<State>, key: &str) -> Option<Color> {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .map(|e| e.fill)
}

#[test]
fn changing_theme_repaints_visible_virtual_rows_without_leaking_into_preview() {
    let mut rt = runtime();
    let mut settings = Settings {
        appearance: AppearanceMode::Light,
        window_material: WindowMaterial::Opaque,
        ..Settings::default()
    };
    show(&mut rt, &settings, "work");
    assert_eq!(fill(&rt, SURFACE), Some(Color::srgb(LIGHT.bg_surface)));
    assert_eq!(fill(&rt, FIRST), Some(Color::srgb(LIGHT.text_strong)));
    assert!(rt.find("sample-row-999").is_none());
    settings.appearance = AppearanceMode::Dark;
    show(&mut rt, &settings, "work");
    assert_eq!(fill(&rt, SURFACE), Some(Color::srgb(DARK.bg_surface)));
    assert_eq!(fill(&rt, FIRST), Some(Color::srgb(DARK.text_strong)));
    assert_eq!(ink(FG), Color::srgb(FG));
}

#[test]
fn system_mode_tracks_the_native_window_while_fixed_mode_keeps_its_colors() {
    let mut rt = runtime();
    let mut settings = Settings {
        appearance: AppearanceMode::System,
        ..Settings::default()
    };
    show(&mut rt, &settings, "work");
    assert_eq!(fill(&rt, SURFACE), Some(Color::srgb(DARK.bg_surface)));
    rt.set_system_dark(false);
    settle(&mut rt);
    assert_eq!(fill(&rt, SURFACE), Some(Color::srgb(LIGHT.bg_surface)));
    settings.appearance = AppearanceMode::Dark;
    show(&mut rt, &settings, "work");
    assert_eq!(fill(&rt, SURFACE), Some(Color::srgb(DARK.bg_surface)));
}

#[test]
fn workspace_overrides_are_scoped_and_missing_themes_use_the_builtin() {
    let mut rt = runtime();
    let mut settings = Settings {
        appearance: AppearanceMode::Dark,
        ..Settings::default()
    };
    settings.environment_themes.set(
        &EnvironmentName::new("work".into()),
        ThemeAppearance::Dark,
        Some(ThemeId(DUSK.into())),
    );
    settings.environment_themes.set(
        &EnvironmentName::new("other".into()),
        ThemeAppearance::Dark,
        Some(ThemeId("missing".into())),
    );
    let source = Arc::new(Source::read(&settings));
    let dusk = source
        .library
        .iter()
        .find(|t| t.id.0 == DUSK)
        .map(|t| t.interface.surface.0);
    let work = source.clone();
    rt.update(move |s, tx| {
        s.home.display.apply(&work, Some("work"), tx);
    });
    settle(&mut rt);
    assert_eq!(fill(&rt, SURFACE), dusk.map(Color::srgb));
    assert_ne!(fill(&rt, SURFACE), Some(Color::srgb(DARK.bg_surface)));
    rt.update(move |s, tx| {
        s.home.display.apply(&source, Some("other"), tx);
    });
    settle(&mut rt);
    assert_eq!(fill(&rt, SURFACE), Some(Color::srgb(DARK.bg_surface)));
}

#[test]
fn the_interface_draws_from_the_chosen_icon_library() {
    let mut rt = Runtime::new(
        State::default(),
        |s: &State, cx| {
            s.home
                .display
                .view(cx, |_| el().key(super::icon_set().label()).size(10., 10.))
        },
        WINDOW,
        Env::new(true, 1.),
    );
    for icon_set in krad_domain::IconSet::ALL {
        let settings = Settings {
            icon_set,
            ..Settings::default()
        };
        show(&mut rt, &settings, "work");
        assert!(rt.find(icon_set.label()).is_some());
    }
}

#[test]
fn reduced_transparency_suppresses_materials() {
    let mut rt = runtime();
    rt.set_system_reduced_transparency(true);
    show(
        &mut rt,
        &Settings {
            appearance: AppearanceMode::Light,
            window_material: WindowMaterial::Glass,
            ..Settings::default()
        },
        "work",
    );
    assert_eq!(fill(&rt, "window"), Some(Color::srgb(LIGHT.backdrop_from)));
    assert_eq!(rt.system_materials().len(), 0);
}

#[cfg(target_os = "macos")]
#[test]
fn only_light_translucent_windows_use_a_backdrop_tint() {
    let mut rt = runtime();
    let mut settings = Settings {
        appearance: AppearanceMode::Light,
        window_material: WindowMaterial::Glass,
        ..Settings::default()
    };
    let tint = "light-window-tint";
    show(&mut rt, &settings, "work");
    assert!(fill(&rt, tint).is_some_and(|color| color.a > 0. && color.a < 1.));
    settings.appearance = AppearanceMode::Dark;
    show(&mut rt, &settings, "work");
    assert!(fill(&rt, tint).is_none());
    settings.appearance = AppearanceMode::Light;
    settings.window_material = WindowMaterial::Opaque;
    show(&mut rt, &settings, "work");
    assert!(fill(&rt, tint).is_none());
}

#[test]
fn cached_diff_lines_repaint_when_the_palette_changes() -> Result<(), &'static str> {
    let mut rt = Runtime::new(
        State::default(),
        |s: &State, cx| {
            let Some(patch) = krad_domain::parse_patch(
                "diff --git a/main.rs b/main.rs\n--- a/main.rs\n+++ b/main.rs\n@@ -1 +1 @@\n-old\n+new\n",
            ).pop() else { return el() };
            let detail = Arc::new(crate::features::session::PreparedDetail::from(patch));
            s.home
                .display
                .view(cx, |_| col().w_full().h_full().child(detail.pinned()))
        },
        WINDOW,
        Env::new(true, 1.),
    );
    let mut settings = Settings {
        appearance: AppearanceMode::Light,
        ..Settings::default()
    };
    show(&mut rt, &settings, "work");
    let light = fill(&rt, "session-diff-line-1").ok_or("missing added line")?;
    settings.appearance = AppearanceMode::Dark;
    show(&mut rt, &settings, "work");
    let dark = fill(&rt, "session-diff-line-1").ok_or("missing added line")?;
    assert_ne!(light, dark);
    Ok(())
}

fn new_chat_runtime() -> Runtime<State> {
    use crate::runtime::profile::{Environment, Group, Profile};
    let mut state = State::default();
    state.home.set_test_profile(Profile {
        environments: vec![Environment {
            groups: vec![Group::default()],
            ..Environment::default()
        }],
        ..Profile::default()
    });
    state.home.navigate(crate::Page::NewChat);
    let mut rt = Runtime::new(state, crate::view, crate::WINDOW, Env::new(true, 1.));
    rt.frame(0.);
    rt
}

#[test]
fn the_new_home_appears_and_leaves_with_its_beta_setting() {
    let mut rt = new_chat_runtime();
    assert!(rt.find("new-chat-headline").is_none());
    let mut settings = Settings::default();
    let source = Source::read(&settings);
    settings.beta.home = krad_domain::HomeDesign::Immersive;
    assert!(!source.matches(&settings));
    show(&mut rt, &settings, "work");
    assert!(rt.find("new-chat-headline").is_some());
    assert!(rt.find("home-arcade").is_some());
    settings.beta.home = krad_domain::HomeDesign::Classic;
    show(&mut rt, &settings, "work");
    assert!(rt.find("new-chat-headline").is_none());
}

#[test]
fn applied_arcade_visibility_tracks_settings_without_a_theme_change() {
    let mut rt = new_chat_runtime();
    assert!(rt.find("home-arcade").is_some());
    let mut settings = Settings::default();
    let source = Source::read(&settings);
    assert!(rt.state.home.display.arcade_enabled());
    settings.arcade = settings.arcade.toggle();
    assert!(!source.matches(&settings));
    show(&mut rt, &settings, "work");
    assert!(!rt.state.home.display.arcade_enabled());
    assert!(rt.find("home-arcade").is_none());
    assert!(rt.find("Next arcade game").is_none());
    assert!(rt.find("new-chat-draft").is_some());
    rt.update(|s, tx| assert!(!crate::shell::commands::poll(s, tx)));
    settings.arcade = settings.arcade.toggle();
    show(&mut rt, &settings, "work");
    assert!(rt.state.home.display.arcade_enabled());
    assert!(rt.find("home-arcade").is_some());
}

#[test]
fn the_interface_scale_follows_the_settings() {
    let mut rt = runtime();
    assert!((rt.state.home.display.scale() - 1.).abs() < f32::EPSILON);
    let mut settings = Settings::default();
    settings.theme_tuning.interface_scale = InterfaceScale::new(130);
    show(&mut rt, &settings, "main");
    assert!((rt.state.home.display.scale() - 1.3).abs() < f32::EPSILON);
}

#[test]
fn a_bigger_interface_scale_zooms_the_whole_window() -> Result<(), &'static str> {
    const WIDTH: f32 = 1200.;
    let state = Box::<State>::default();
    let mut rt = Runtime::new(*state, crate::view, (WIDTH, 900.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    settle(&mut rt);
    let right = |rt: &Runtime<State>| {
        rt.presented("workspace-frame")
            .map(|(bounds, _)| bounds[0] + bounds[2])
            .ok_or("missing frame")
    };
    let normal = right(&rt)?;
    let mut settings = Settings::default();
    let scale = InterfaceScale::new(InterfaceScale::MAX);
    settings.theme_tuning.interface_scale = scale;
    let source = Arc::new(Source::read(&settings));
    rt.update(move |s, tx| {
        s.home.display.apply(&source, None, tx);
    });
    settle(&mut rt);
    let narrower = normal - right(&rt)?;
    assert!(
        (narrower - (WIDTH - WIDTH / scale.factor())).abs() < 1.,
        "{narrower}"
    );
    Ok(())
}
