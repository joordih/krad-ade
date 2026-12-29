use super::fold::{Fold, RAIL, RAIL_CONTENT};
use super::*;
use crate::{
    runtime::profile::{self, Profile},
    test_support::press,
    view as app_view, WINDOW,
};
use rune::{Env, Runtime};

const FRAME: f64 = 1. / 60.;

const SETTLED: usize = 45;
const NARROW: f32 = 600.;
const ENTRY: &str = "rail-session-0-0";
const TOLERANCE: f32 = 0.1;

fn scene(width: f32) -> Runtime<State> {
    let mut state = State::default();
    state.home.profile = Load::Ready(Profile {
        environments: vec![Environment {
            groups: vec![Group {
                name: "Krad".into(),
                sessions: vec![profile::Session {
                    id: Some(krad_domain::SessionId(1)),
                    title: "Split runtime".into(),
                    ..Default::default()
                }],
                ..Group::default()
            }],
            ..Environment::default()
        }],
        ..Profile::default()
    });
    let mut rt = Runtime::new(
        state,
        app_view,
        (width, WINDOW.1),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

fn rail_width(rt: &Runtime<State>) -> Option<f32> {
    rt.presented(RAIL).map(|(bounds, _)| bounds[2])
}

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..SETTLED {
        rt.frame(FRAME);
    }
}

#[test]
fn fold_states_follow_the_window_and_the_toggle() {
    assert_eq!(Fold::new(false, false), Fold::Drawer);
    assert_eq!(Fold::new(false, true), Fold::Drawer);
    assert_eq!(Fold::new(true, false), Fold::Open);
    assert_eq!(Fold::new(true, true), Fold::Folded);
    let m = Model::default();
    assert!((Fold::Open.width(&m, 1200.) - super::super::sidebar::WIDTH).abs() < f32::EPSILON);
    assert!(Fold::Folded.width(&m, 1200.).abs() < f32::EPSILON);
    assert!(Fold::Drawer.width(&m, 1200.).abs() < f32::EPSILON);
}

#[test]
fn toggling_the_sidebar_folds_the_rail_through_its_width_and_back() {
    let mut rt = scene(WINDOW.0);
    assert!(rail_width(&rt).is_some_and(|w| (w - 240.).abs() < TOLERANCE));
    assert!(rt.find(ENTRY).is_some());
    press(&mut rt, "Toggle sidebar");
    assert!(rt.state.home.collapsed);
    rt.frame(FRAME);
    let midway = rail_width(&rt);
    assert!(
        midway.is_some_and(|w| w > TOLERANCE && w < 240. - TOLERANCE),
        "rail at {midway:?}"
    );
    settle(&mut rt);
    assert!(rail_width(&rt).is_some_and(|w| w.abs() < TOLERANCE));
    assert!(rt.find(RAIL_CONTENT).is_none());
    assert!(rt.find(ENTRY).is_none());
    let detail = rt.presented("home-session-detail").map(|(b, _)| b[0]);
    assert!(
        detail.is_some_and(|x| (x - 8.).abs() < TOLERANCE),
        "detail at {detail:?}"
    );
    press(&mut rt, "Toggle sidebar");
    assert!(!rt.state.home.collapsed);
    settle(&mut rt);
    assert!(rail_width(&rt).is_some_and(|w| (w - 240.).abs() < TOLERANCE));
    assert!(rt.find(ENTRY).is_some());
}

#[test]
fn the_sidebar_island_is_off_until_settings_turn_it_on() {
    let entry = |rt: &Runtime<State>| rt.presented(ENTRY).map_or(0., |(bounds, _)| bounds[0]);
    let mut rt = scene(WINDOW.0);
    let plain = entry(&rt);
    let mut settings = krad_domain::Settings::default();
    settings.sidebar.surface = settings.sidebar.surface.toggled();
    let source = std::sync::Arc::new(crate::ui::theme::Source::read(&settings));
    assert!(!rt.state.home.display.sidebar().is_island());
    rt.update(|s, tx| assert!(s.home.display.sync(Some(&source), None, None, tx)));
    settle(&mut rt);
    assert!(rt.state.home.display.sidebar().is_island());
    assert!(entry(&rt) > plain);
    assert!(rail_width(&rt).is_some_and(|w| (w - 240.).abs() < TOLERANCE));
}

#[test]
fn folded_sidebar_leaves_room_for_both_chat_and_changes() -> Result<(), &'static str> {
    let mut rt = scene(1140.);
    rt.update(|s, tx| {
        s.home.collapsed = true;
        s.home.detail.show_changes(1124., tx);
    });
    settle(&mut rt);
    let (chat, _) = rt.presented("session-chat").ok_or("chat")?;
    let (side, _) = rt.presented("session-side").ok_or("side")?;
    assert!((chat[0] - FRAME_INSET).abs() < TOLERANCE, "{chat:?}");
    assert!(chat[2] >= 500.);
    assert!(side[0] >= chat[0] + chat[2]);
    Ok(())
}

#[test]
fn reduced_motion_folds_the_rail_at_once() {
    let mut rt = scene(WINDOW.0);
    rt.set_system_reduced_motion(true);
    rt.frame(FRAME);
    press(&mut rt, "Toggle sidebar");
    rt.frame(FRAME);
    assert!(rail_width(&rt).is_some_and(|w| w.abs() < TOLERANCE));
}

#[test]
fn narrow_windows_keep_the_drawer_instead_of_a_folding_rail() {
    let mut rt = scene(NARROW);
    assert!(rt.find(RAIL).is_none());
    press(&mut rt, "Toggle sidebar");
    assert!(!rt.state.home.collapsed);
    assert!(rt.find(RAIL).is_none());
    assert!(rt.find("project-drawer").is_some());
}

#[test]
fn home_centers_the_message_box_in_the_available_page() -> Result<(), &'static str> {
    let mut rt = scene(WINDOW.0);
    for folded in [false, true] {
        rt.update(|s, tx| {
            s.home.collapsed = folded;
            s.home.new_chat(tx);
        });
        rt.settle_all();
        rt.frame(FRAME);
        let (page, _) = rt.presented("home-composer").ok_or("Home")?;
        let (input, _) = rt.presented("new-chat-composer").ok_or("message")?;
        for axis in 0..2 {
            let center = |r: [f32; 4]| r[axis] + r[axis + 2] / 2.;
            assert!(
                (center(page) - center(input)).abs() < 1.,
                "{page:?} {input:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn gateway_mounts_visible_choices_and_discards_edits() -> Result<(), &'static str> {
    use crate::features::settings::{
        adapter::{Loaded, Update},
        Model as SettingsModel,
    };
    use krad_domain::{GatewayModel, LoginPlace, ModelOffer, Vendor};
    let mut rt = scene(WINDOW.0);
    let mut model = SettingsModel::from_settings(krad_domain::Settings::default());
    model.apply(Update::Loaded(Box::new(Loaded {
        runners: krad_protocol::RunnersSnapshot::default(),
        settings: krad_domain::Settings::default(),
        health: Vec::new(),
        agents: Vec::new(),
        models: Vec::new(),
        gateway: krad_protocol::GatewayState::Ready {
            place: LoginPlace::Keyring,
            models: (0..1000)
                .map(|i| GatewayModel {
                    offer: ModelOffer {
                        value: format!("model-{i}"),
                        ..Default::default()
                    },
                    vendor: Vendor::Other,
                })
                .collect(),
        },
    })));
    model.show(crate::shell::SettingsPage::Gateway);
    rt.update(|s, _| {
        s.home.settings = Load::Ready(model);
        s.home.navigate(Page::Settings);
    });
    rt.settle_all();
    rt.frame(FRAME);
    assert!(rt.find("gateway-model-999").is_none());
    press(&mut rt, "gateway-model-0");
    assert_eq!(
        rt.state
            .home
            .settings_ref()
            .ok_or("settings")?
            .settings
            .gateway
            .models
            .len(),
        1
    );
    press(&mut rt, "settings-discard");
    assert_eq!(
        rt.state
            .home
            .settings_ref()
            .ok_or("settings")?
            .settings
            .gateway
            .models
            .len(),
        0
    );
    Ok(())
}

#[test]
fn resizing_the_sidebar_keeps_the_group_visible_across_navigation() {
    let mut rt = scene(1400.);
    rt.set_system_reduced_motion(true);
    let (x, y) = rt.find("Resize sidebar").unwrap_or_default();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(FRAME);
    rt.pointer_move(x + 80., y);
    rt.frame(FRAME);
    rt.pointer_up(x + 80., y);
    settle(&mut rt);
    assert!(rail_width(&rt).is_some_and(|w| (w - 320.).abs() < TOLERANCE));
    for action in [ENTRY, "Home"] {
        press(&mut rt, action);
        settle(&mut rt);
        assert!(rt.find("project-0").is_some());
        assert!(rail_width(&rt).is_some_and(|w| (w - 320.).abs() < TOLERANCE));
    }
}
