use super::*;
use crate::{runtime::bridge::Request, runtime::profile::Profile, test_support::press, State};
use krad_domain::{
    AgentStatus, PlanUsage, UsageFailure, UsageIndicator, UsageReading, UsageWindow, WindowSpan,
};
use krad_protocol::{UsageCommand, UsageShown};
use rune::{Env, Runtime};

fn shown(host: Host, used: u16) -> EventKind {
    EventKind::UsageShown(UsageShown {
        host,
        harness: AgentPreset::ClaudeCode,
        note: None,
        reading: Some(UsageReading::Fresh(PlanUsage {
            windows: vec![UsageWindow {
                span: WindowSpan::Weekly,
                scope: None,
                used,
                resets_at: None,
                limited: false,
            }],
            ..PlanUsage::default()
        })),
    })
}

#[test]
fn usage_only_follows_the_visible_workspace_and_stops_when_hidden() -> Result<(), &'static str> {
    let mut fold = project_fold();
    fold.event(settings_with(&[]));
    let mut other = EnvironmentData::empty(EnvironmentName::new("other".into()));
    other.host = remote();
    fold.event(EventKind::EnvironmentOpened {
        environment: Box::new(other),
    });
    let (mut bridge, input) = linked(&fold);
    bridge.place_usage(Some(ENV));
    assert!(input.try_recv().is_err());
    fold.event(found_here(vec![AgentPreset::ClaudeCode]));
    bridge.composer.replace(fold.catalog(), None);
    bridge.place_usage(Some(ENV));
    assert!(
        matches!(input.try_recv(),Ok(Request::Usage(UsageCommand::Place{spot:Some(spot)})) if spot.environment.as_ref().map(EnvironmentName::as_str)==Some(ENV))
    );
    fold.event(shown(Host::Local, 13));
    fold.event(shown(remote(), 87));
    bridge.composer.replace(fold.catalog(), None);
    bridge.place_usage(Some(ENV));
    assert!(input.try_recv().is_err());
    assert!(bridge.usage("other").is_none());
    bridge.place_usage(Some("other"));
    assert!(
        matches!(input.try_recv(),Ok(Request::Usage(UsageCommand::Place{spot:Some(spot)})) if spot.environment.as_ref().map(EnvironmentName::as_str)==Some("other"))
    );
    assert!(bridge.usage(ENV).is_none());
    let (_, mut entries) = bridge.usage("other").ok_or("missing remote usage")?;
    let (_, entry) = entries.next().ok_or("missing agent")?;
    assert_eq!(
        entry
            .and_then(|e| e.reading.as_ref()?.usage()?.primary())
            .map(|w| w.used),
        Some(87)
    );
    drop(entries);
    let mut settings = krad_domain::Settings::default();
    settings.plan_usage.indicator = UsageIndicator::Hidden;
    fold.event(EventKind::SettingsChanged {
        settings: Box::new(settings),
    });
    bridge.composer.replace(fold.catalog(), None);
    bridge.place_usage(None);
    assert!(matches!(
        input.try_recv(),
        Ok(Request::Usage(UsageCommand::Place { spot: None }))
    ));
    bridge.refresh_usage();
    bridge.place_usage(Some(ENV));
    assert!(bridge.usage(ENV).is_some());
    Ok(())
}

#[test]
fn a_runtime_usage_snapshot_renders_and_refreshes_in_the_workspace(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut setup = krad_runtime::RuntimeSetup::default();
    setup.environments.state.environments.push(environment());
    let handle = krad_runtime::Runtime::start(setup)?;
    let command = Command::Usage(UsageCommand::Statusline {
        host: Host::Local,
        status: AgentStatus {
            five_hour_used: Some(42),
            seven_day_used: Some(17),
            ..AgentStatus::default()
        },
    });
    let timeout = Duration::from_secs(3);
    assert_eq!(
        handle
            .send(handle.next_request(), command)
            .wait_timeout(timeout)?,
        Reply::Accepted
    );
    let mut fold = Fold::default();
    fold.replace(
        handle
            .snapshot(krad_protocol::Scope::Runtime)
            .wait_timeout(timeout)?,
    );
    let (mut bridge, input) = linked(&fold);
    bridge.place_usage(Some(ENV));
    let _ = input.try_recv();
    let mut s = State::default();
    s.home.set_test_profile(Profile {
        environments: vec![environment().into()],
        ..Profile::default()
    });
    s.home.bridge = bridge;
    let mut rt = Runtime::new(s, crate::view, (1440., 840.), Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.frame(0.);
    assert!(rt.find("usage-bar").is_none());
    press(&mut rt, "Usage");
    assert!(rt.find("usage-panel").is_some());
    let labels = rt.a11y_json();
    assert!(labels.contains("58%") && labels.contains("83%"));
    assert!(matches!(
        input.try_recv(),
        Ok(Request::Usage(UsageCommand::Place { spot: Some(_) }))
    ));
    press(&mut rt, "Refresh usage");
    assert!(matches!(
        input.try_recv(),
        Ok(Request::Usage(UsageCommand::Place { spot: Some(_) }))
    ));
    assert!(matches!(
        input.try_recv(),
        Ok(Request::Usage(UsageCommand::Refresh))
    ));
    let mut reading = fold
        .usage
        .entries
        .values()
        .next()
        .ok_or("missing snapshot")?
        .as_ref()
        .clone();
    reading.reading = UsageReading::after(
        reading.reading,
        Err(UsageFailure::SignedOut),
        std::time::SystemTime::now(),
    )
    .into();
    fold.event(EventKind::UsageShown(reading));
    rt.update(|s, _| {
        s.home.bridge.composer.replace(fold.catalog(), None);
        s.home.bridge.place_usage(Some(ENV));
    });
    rt.frame(0.);
    let stale = rt.a11y_json();
    assert!(
        stale.contains("Signed out")
            && stale.contains("Showing the last reading")
            && stale.contains("58%")
    );
    assert!(input.try_recv().is_err());
    press(&mut rt, "Close usage");
    rt.frame(0.);
    assert!(rt.find("usage-bar").is_none());
    assert!(rt.find("Refresh usage").is_none());
    rt.update(|s, _| s.home.bridge.place_usage(None));
    press(&mut rt, "Usage");
    assert!(rt.a11y_json().contains("58%"));
    Ok(())
}
