mod ownership;
use super::*;
use crate::{
    features::kraddies::{view, Action},
    runtime::profile::Profile,
    test_support::press,
    Page,
};
use krad_domain::{
    AgentPreset, Automation, AutomationId, HeatMetric, Kraddie, KraddieCompass, KraddieMemory,
    KraddieMind, MemoryLine, Switch, Trigger,
};
use krad_protocol::{AutomationState, KraddieState, KraddiesSnapshot};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

fn sample() -> Result<Profile, Box<dyn std::error::Error>> {
    let mut p = Profile::default();
    for name in ["First", "Second"] {
        let person = Kraddie::new(name.parse()?, AgentPreset::ClaudeCode);
        let mut automation = Automation::new(AutomationId::FIRST, "Manual routine".parse()?);
        automation.triggers.push(Trigger::Manual);
        let mut memory = KraddieMemory::default();
        memory.add("Keep dependencies minimal")?;
        memory.add("Prefer small pull requests")?;
        let compass =
            KraddieCompass::try_from("# Compass\n\nRun `cargo check` before shipping.".to_owned())?;
        p.kraddies.push(KraddieRecord {
            person,
            profile: krad_store::KraddieProfileFiles {
                mind: KraddieMind { compass, memory },
                activity: krad_domain::KraddieActivity::default(),
            },
            chats: krad_domain::DigestBook::default(),
            routines: vec![ShelvedAutomation {
                automation,
                history: krad_domain::KraddieHistory::default(),
            }],
        });
    }
    Ok(p)
}

fn runtime(page: Page, width: f32) -> Runtime<State> {
    let mut rt = Runtime::new(
        {
            let mut state = State {
                page,
                ..State::default()
            };
            state.home.kraddies.live = Some(sample().unwrap_or_default().kraddies);
            state
        },
        |s, cx| {
            row().w_full().h_full().child(view(
                &s.home.kraddies,
                &Profile::default(),
                s.page,
                cx.window_size().0,
            ))
        },
        (width, 720.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

fn visible(rt: &Runtime<State>, key: &str, width: f32) {
    let rect = rt.presented(key).map(|(r, _)| r);
    assert!(
        rect.is_some_and(|[x, y, w, h]| x >= -0.1
            && x + w <= width + 0.1
            && w > 0.
            && y >= -0.1
            && y + h <= 720.1
            && h > 0.),
        "{key} at {rect:?} in {width}"
    );
}

fn type_text(rt: &mut Runtime<State>, value: &str) {
    rt.key(KeyEvent {
        key: Key::Text(value.into()),
        mods: Mods::default(),
    });
    rt.frame(0.);
}

#[test]
fn switching_kraddies_and_tabs_preserves_the_activity_metric() {
    for width in [540., 820., 1400.] {
        let mut rt = runtime(Page::Kraddie, width);
        visible(&rt, "Cost", width);
        visible(&rt, "profile-Chats", width);
        press(&mut rt, "Tokens");
        press(&mut rt, "person-Second");
        for (index, tab) in [
            "Compass",
            "Keepsakes",
            "Automations",
            "At a glance",
            "Chats",
        ]
        .into_iter()
        .enumerate()
        {
            press(&mut rt, &format!("profile-{tab}"));
            let tab_id = [1, 2, 3, 0, 4][index];
            assert!(rt.find(&format!("profile-content-{tab_id}")).is_some());
        }
        assert_eq!(
            rt.state
                .home
                .kraddies
                .selected
                .as_ref()
                .map(KraddieId::as_str),
            Some("second")
        );
        assert_eq!(rt.state.home.kraddies.tab, 4);
        assert_eq!(rt.state.home.kraddies.metric, HeatMetric::Tokens);
    }
}

#[test]
fn sheet_uses_both_owner_and_routine_id() -> Result<(), Box<dyn std::error::Error>> {
    let p = sample()?;
    for width in [480., 820., 1400.] {
        let mut rt = runtime(Page::Automations, width);
        let key = format!("{}-1", p.kraddies[1].person.id());
        visible(&rt, &key, width);
        press(&mut rt, &key);
        assert_eq!(
            rt.state
                .home
                .kraddies
                .detail(&p.kraddies)
                .map(|(owner, _)| owner.person.name.as_str()),
            Some("Second")
        );
        for _ in 0..8 {
            rt.frame(0.1);
        }
        visible(&rt, "live-routine-sheet", width);
        visible(&rt, "Close automation", width);
        press(&mut rt, "Close automation");
        assert!(rt.state.home.kraddies.sheet.is_none());
    }
    Ok(())
}

#[test]
fn toggling_automation_switches_queues_switch_action() -> Result<(), Box<dyn std::error::Error>> {
    let p = sample()?;
    let first_id = p.kraddies[0].person.id();
    let expected_key = AutomationKey::new(first_id.clone(), AutomationId::FIRST);

    let mut rt = runtime(Page::Automations, 1200.);
    press(&mut rt, &format!("auto-switch-{first_id}-1"));
    assert!(rt.state.home.kraddies.sheet.is_none());
    assert_eq!(
        rt.state.home.kraddies.take_action(),
        Some(Action::SwitchAutomation {
            automation: expected_key.clone(),
            switch: Switch::Off,
        })
    );
    press(&mut rt, &format!("auto-switch-{first_id}-1"));
    assert_eq!(
        rt.state.home.kraddies.take_action(),
        Some(Action::SwitchAutomation {
            automation: expected_key.clone(),
            switch: Switch::On,
        })
    );

    let mut kraddie_rt = runtime(Page::Kraddie, 1200.);
    press(&mut kraddie_rt, "profile-Automations");
    press(&mut kraddie_rt, "kraddie-switch-1");
    assert_eq!(
        kraddie_rt.state.home.kraddies.take_action(),
        Some(Action::SwitchAutomation {
            automation: expected_key,
            switch: Switch::Off,
        })
    );
    Ok(())
}

#[test]
fn sheet_run_now_queues_action_and_shows_spinner() -> Result<(), Box<dyn std::error::Error>> {
    let p = sample()?;
    let id = p.kraddies[0].person.id();
    let mut rt = runtime(Page::Automations, 1200.);
    press(&mut rt, &format!("{id}-1"));
    for _ in 0..8 {
        rt.frame(0.1);
    }
    press(&mut rt, "live-run-now");
    assert_eq!(
        rt.state.home.kraddies.take_action(),
        Some(Action::RunAutomation(AutomationKey::new(
            id,
            AutomationId::FIRST
        )))
    );
    assert!(rt.find("live-running-row").is_some());
    assert!(rt.find("run-spinner").is_some());
    Ok(())
}

#[test]
fn sheet_says_saved_triggers_do_not_run_in_rune() -> Result<(), Box<dyn std::error::Error>> {
    let id = sample()?.kraddies[0].person.id();
    let mut rt = runtime(Page::Automations, 1200.);
    press(&mut rt, &format!("{id}-1"));
    for _ in 0..8 {
        rt.frame(0.1);
    }
    assert!(rt.find("saved-triggers-note").is_some());
    visible(&rt, "automations-manual-note", 1200.);
    assert!(rt.find("live-run-now").is_some());
    Ok(())
}

#[test]
fn sidebar_never_promises_a_next_scheduled_run() -> Result<(), Box<dyn std::error::Error>> {
    let mut record = sample()?.kraddies.remove(0);
    record.routines[0].automation.triggers = vec![TriggerPreset::EveryHour.trigger()];
    let status = crate::features::kraddies::sidebar::sidebar_status(&record);
    assert!(!status.contains("next run"), "{status}");
    assert!(crate::features::kraddies::has_saved_triggers(&record));
    record.routines[0].automation.triggers = vec![Trigger::Manual];
    assert!(!crate::features::kraddies::has_saved_triggers(&record));
    Ok(())
}

#[test]
fn forgetting_keepsake_queues_action_and_collapses_row() -> Result<(), Box<dyn std::error::Error>> {
    let p = sample()?;
    let id = p.kraddies[0].person.id();
    let mut rt = runtime(Page::Kraddie, 1200.);
    press(&mut rt, "profile-Keepsakes");
    let second_y = |rt: &Runtime<State>| {
        crate::test_support::relative_top(rt, "forget-1", "profile-content-2")
    };
    let before = second_y(&rt);
    press(&mut rt, "forget-0");
    assert_eq!(
        rt.state.home.kraddies.take_action(),
        Some(Action::ForgetMemory {
            kraddie: id,
            line: MemoryLine {
                index: 0,
                text: "Keep dependencies minimal".to_owned(),
            },
        })
    );
    for _ in 0..40 {
        rt.frame(1. / 60.);
    }
    assert!((before - second_y(&rt) - 49.).abs() < 1.);
    Ok(())
}

#[test]
fn hero_actions_and_compass_save_queue_expected_actions() -> Result<(), Box<dyn std::error::Error>>
{
    let p = sample()?;
    let id = p.kraddies[0].person.id();
    let mut rt = runtime(Page::Kraddie, 1200.);
    press(&mut rt, "hero-new-chat");
    assert_eq!(
        rt.state.home.kraddies.take_action(),
        Some(Action::OpenChat(id.clone()))
    );
    press(&mut rt, "hero-run-rounds");
    assert_eq!(
        rt.state.home.kraddies.take_action(),
        Some(Action::RunRounds(id.clone()))
    );
    press(&mut rt, "profile-Compass");
    press(&mut rt, "compass-edit");
    press(&mut rt, "compass-input");
    type_text(&mut rt, " Always test.");
    press(&mut rt, "compass-save");
    let action = rt.state.home.kraddies.take_action();
    assert!(
        matches!(
            &action,
            Some(Action::SaveCompass { kraddie, compass })
                if *kraddie == id && compass.as_str().contains("Always test.")
        ),
        "expected SaveCompass, got {action:?}"
    );
    Ok(())
}

#[test]
fn create_kraddie_and_create_automation_forms_queue_actions() {
    let mut rt = runtime(Page::Kraddie, 1200.);
    press(&mut rt, "new-kraddie");
    press(&mut rt, "new-kraddie-name");
    type_text(&mut rt, "Bolt");
    press(&mut rt, "create-kraddie-submit");
    let created = rt.state.home.kraddies.take_action();
    assert!(
        matches!(&created, Some(Action::SaveKraddie { kraddie, replaced: None }) if kraddie.name.as_str() == "Bolt"),
        "expected SaveKraddie, got {created:?}"
    );

    let mut auto_rt = runtime(Page::Automations, 1200.);
    press(&mut auto_rt, "new-automation");
    for _ in 0..8 {
        auto_rt.frame(0.1);
    }
    assert!(auto_rt.find("new-automation-starts-off").is_some());
    press(&mut auto_rt, "new-automation-name");
    type_text(&mut auto_rt, "Deps audit");
    press(&mut auto_rt, "auto-trigger-Daily 03:00");
    press(&mut auto_rt, "create-automation-submit");
    let created_auto = auto_rt.state.home.kraddies.take_action();
    assert!(
        matches!(
            &created_auto,
            Some(Action::CreateAutomation { kraddie, automation })
                if kraddie.as_str() == "first"
                    && automation.name.as_str() == "Deps audit"
                    && automation.id == AutomationId(2)
                    && automation.switch == Switch::Off
                    && automation.schedules().next().is_some()
        ),
        "expected CreateAutomation, got {created_auto:?}"
    );
}

#[test]
fn apply_snapshot_overlays_live_state_and_clears_optimistic_overrides(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut rt = runtime(Page::Automations, 1200.);
    let bolt = Kraddie::new("Bolt".parse()?, AgentPreset::Codex);
    let bolt_id = bolt.id();
    let mut routine = Automation::new(AutomationId::FIRST, "Nightly audit".parse()?);
    routine.switch = Switch::Off;
    let mut state = KraddieState::new(bolt);
    state.automations.push(AutomationState {
        automation: routine,
        history: krad_domain::KraddieHistory::default(),
    });
    let key = AutomationKey::new(bolt_id.clone(), AutomationId::FIRST);
    rt.state.home.kraddies.run_automation(key.clone());
    let _ = rt.state.home.kraddies.take_action();
    assert!(rt.state.home.kraddies.running.contains(&key));

    rt.update(|s, _| {
        s.home.kraddies.apply_snapshot(KraddiesSnapshot {
            opened_at: None,
            kraddies: vec![state],
            digests: Vec::new(),
        });
    });
    rt.frame(0.);

    assert!(rt.state.home.kraddies.running.is_empty());
    assert!(rt.find(&format!("{bolt_id}-1")).is_some());
    assert!(rt.find("first-1").is_none());
    Ok(())
}

#[test]
fn a_refused_switch_flips_back_and_shows_a_dismissible_notice(
) -> Result<(), Box<dyn std::error::Error>> {
    let p = sample()?;
    let first_id = p.kraddies[0].person.id();
    let mut rt = runtime(Page::Automations, 1200.);
    press(&mut rt, &format!("auto-switch-{first_id}-1"));
    let action = rt
        .state
        .home
        .kraddies
        .take_action()
        .ok_or("missing switch")?;
    rt.update(|s, _| {
        s.home
            .kraddies
            .apply(crate::features::kraddies::adapter::Update::Refused {
                action,
                message: "Automation not found".to_owned(),
            });
    });
    rt.frame(0.);
    let key = AutomationKey::new(first_id, AutomationId::FIRST);
    assert_eq!(
        rt.state.home.kraddies.switch_for(&key, Switch::On),
        Switch::On
    );
    visible(&rt, "kraddie-notice", 1200.);
    press(&mut rt, "kraddie-notice-dismiss");
    assert!(rt.find("kraddie-notice").is_none());
    Ok(())
}

#[test]
fn switching_pages_and_toggling_studio_keeps_sibling_identity() {
    let mut rt = runtime(Page::Automations, 1200.);
    rt.enable_key_warnings();
    let check = |rt: &Runtime<State>| {
        assert_eq!(rt.key_warnings(), Some([].as_slice()));
    };
    rt.update(|s, _| s.page = Page::Kraddie);
    rt.frame(0.);
    check(&rt);
    for _ in 0..2 {
        press(&mut rt, "hero-studio");
        check(&rt);
    }
    rt.update(|s, _| s.page = Page::Automations);
    rt.frame(0.);
    check(&rt);
}

#[test]
fn studio_edit_queues_kraddie_and_compass_updates() {
    let mut rt = runtime(Page::Kraddie, 1200.);
    press(&mut rt, "hero-studio");
    assert!(rt.find("studio-panel").is_some());
    press(&mut rt, "studio-harness-Codex");
    press(&mut rt, "studio-bio");
    type_text(&mut rt, " Extra rule.");
    press(&mut rt, "studio-save");
    let first_action = rt.state.home.kraddies.take_action();
    assert!(
        matches!(
            &first_action,
            Some(Action::SaveKraddie { kraddie, replaced: Some(original) })
                if kraddie.harness == AgentPreset::Codex && original.as_str() == "first"
        ),
        "expected SaveKraddie, got {first_action:?}"
    );
    let second_action = rt.state.home.kraddies.take_action();
    assert!(
        matches!(
            &second_action,
            Some(Action::SaveCompass { compass, .. }) if compass.as_str().contains("Extra rule.")
        ),
        "expected SaveCompass, got {second_action:?}"
    );
    assert!(rt.find("studio-panel").is_none());
}

#[test]
fn compass_replaces_trail_and_releases_it_after_the_fade() {
    let mut rt = runtime(Page::Kraddie, 1400.);
    let trail = "profile-scroll-0";
    let compass = "profile-scroll-1";
    assert_eq!(rt.presented(trail).map(|(_, alpha)| alpha), Some(1.));
    press(&mut rt, "profile-Compass");
    rt.frame(0.08);
    for key in [trail, compass] {
        assert!(
            rt.presented(key)
                .is_some_and(|(_, alpha)| alpha > 0. && alpha < 1.),
            "{key} {:?}",
            rt.presented(key)
        );
    }
    assert!(rt.find("Cost").is_none());
    for _ in 0..24 {
        rt.frame(1. / 60.);
    }
    assert!(rt.presented(trail).is_none());
    assert_eq!(rt.presented(compass).map(|(_, alpha)| alpha), Some(1.));
}

#[test]
fn reduced_motion_keeps_the_profile_panel_stationary() {
    let mut rt = runtime(Page::Kraddie, 1400.);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    let panel = "profile-scroll-1";
    press(&mut rt, "profile-Compass");
    let start = rt.presented(panel);
    rt.frame(0.06);
    let midway = rt.presented(panel);
    for _ in 0..8 {
        rt.frame(1. / 60.);
    }
    let end = rt.presented(panel);
    assert_eq!(start.map(|(rect, _)| rect), end.map(|(rect, _)| rect));
    assert!(
        midway.is_some_and(|(_, alpha)| alpha > 0. && alpha < 1.),
        "{midway:?}"
    );
    assert_eq!(end.map(|(_, alpha)| alpha), Some(1.));
}
