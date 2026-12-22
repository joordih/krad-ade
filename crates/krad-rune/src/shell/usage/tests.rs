use super::*;
use crate::test_support::press;
use crate::{
    features::palette::TestProject,
    runtime::bridge::Bridge,
    shell::{commands, Profile},
    WINDOW,
};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

fn wait(rt: &mut Runtime<State>, done: impl Fn(&Model) -> bool) -> Result<(), &'static str> {
    let end = Instant::now() + Duration::from_secs(8);
    while Instant::now() < end {
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.01);
        if done(&rt.state.home) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err("usage did not settle")
}

#[test]
fn usage_palette_opens_reports_without_changing_settings() -> Result<(), Box<dyn std::error::Error>>
{
    let profile = TestProject::new("usage-settings", &["placeholder"])?;
    let file = krad_store::settings_file_in(&profile.0);
    let mut state = State::default();
    state.home.set_test_profile(Profile::default());
    state.home.bridge =
        Bridge::for_connection(crate::runtime::connection::connect_in(&profile.0)?.ok_or("busy")?)?;
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.frame(0.);
    wait(&mut rt, |m| m.bridge.connected())?;
    rt.update(commands::open_palette);
    rt.frame(0.);
    for key in [Key::Text(TITLE.into()), Key::Enter] {
        rt.key(KeyEvent {
            key,
            mods: Mods::NONE,
        });
        rt.frame(0.);
    }

    assert!(rt.find("usage-panel").is_some());
    assert!(rt.find("usage-bar").is_none());
    press(&mut rt, "Cost");
    wait(&mut rt, |m| m.usage.spend.is_some())?;
    press(&mut rt, "Tokens");
    assert!(rt.state.home.usage.tab == Tab::Tokens);
    press(&mut rt, "Limits");
    press(&mut rt, "usage-provider");
    press(&mut rt, "usage-option-Codex");
    assert_eq!(
        rt.state.home.usage.provider,
        Some(SpendSource::Provider(AgentPreset::Codex))
    );
    press(&mut rt, "Close usage");
    assert!(rt.find("usage-panel").is_none());
    drop(rt);
    assert!(!file.exists());
    Ok(())
}

#[test]
fn usage_thresholds_and_reset_times_match_the_plan() {
    let warn = krad_domain::PlanUsageSettings::default().warn_at;
    let mut window = UsageWindow {
        span: WindowSpan::Weekly,
        scope: None,
        used: 79,
        limited: false,
        resets_at: None,
    };
    assert_eq!(tone(&window, warn), ONLINE);
    window.used = 80;
    assert_eq!(tone(&window, warn), WAITING);
    window.limited = true;
    assert_eq!(tone(&window, warn), crate::ui::widgets::RED);
    window.limited = false;
    window.used = 100;
    assert_eq!(tone(&window, warn), crate::ui::widgets::RED);
    for (seconds, expected) in [(12, "<1m"), (180, "3m"), (3660, "1h 1m"), (93600, "1d 2h")] {
        assert_eq!(remaining(Duration::from_secs(seconds)), expected);
    }
}

fn report_codex_usage(
    runtime: &krad_runtime::RuntimeHandle,
) -> Result<(), Box<dyn std::error::Error>> {
    let heard = krad_protocol::Command::Usage(krad_protocol::UsageCommand::Heard {
        host: krad_domain::Host::Local,
        harness: AgentPreset::Codex,
        news: krad_protocol::UsageNews::Read {
            usage: krad_domain::PlanUsage::default(),
        },
    });
    runtime
        .send(runtime.next_request(), heard)
        .wait_timeout(Duration::from_secs(5))?;
    Ok(())
}

#[test]
fn usage_filters_real_chat_totals_by_environment_and_provider(
) -> Result<(), Box<dyn std::error::Error>> {
    use krad_domain::{ChatUsage, EnvironmentData, EnvironmentName, Spend, TerminalNode};
    let mut setup = krad_runtime::RuntimeSetup::default();
    for (name, amount) in [("First", 100), ("Second", 300)] {
        let mut env = EnvironmentData::empty(EnvironmentName::new(name.into()));
        for (i, harness) in [
            AgentPreset::ClaudeCode,
            AgentPreset::Codex,
            AgentPreset::Codex,
        ]
        .into_iter()
        .enumerate()
        {
            let mut node: TerminalNode = serde_json::from_value(
                serde_json::json!({"id":i+1,"title":"Chat","state":"Idle","kind":"Chat"}),
            )?;
            node.harness = Some(harness);
            let mut spent = Spend::default();
            spent.tokens.input = amount;
            spent.cost = krad_domain::UsdCost::from_nanos(amount * 10_000_000);
            node.usage = ChatUsage::continuing(spent);
            env.nodes.push(node);
        }
        env.retire_chat_usage(env.nodes[0].id);
        setup.environments.state.environments.push(env);
    }
    let mut state = State::default();
    state.home.set_test_profile(Profile {
        environments: setup
            .environments
            .state
            .environments
            .clone()
            .into_iter()
            .map(Into::into)
            .collect(),
        ..Profile::default()
    });
    let runtime = krad_runtime::Runtime::start(setup)?;
    report_codex_usage(&runtime)?;
    state.home.bridge = Bridge::for_client(krad_client::InProcess::new(runtime))?;
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.frame(0.);
    wait(&mut rt, |m| m.bridge.connected())?;
    // The inspector asks the existing feed for just one chat, not a provider total.
    let target = krad_protocol::AgentRef {
        environment: EnvironmentName::new("Second".into()),
        terminal: krad_domain::TerminalId(2),
    };
    let Load::Pending(reply) = rt.state.home.bridge.chat_spend(&target) else {
        return Err("Chat usage request was not queued".into());
    };
    assert_eq!(
        reply.recv_timeout(Duration::from_secs(5))??.tokens.input,
        300
    );
    wait(&mut rt, |m| m.usage.spend.is_some())?;
    wait(&mut rt, |m| m.bridge.usage("First").is_some())?;
    assert!(rt.find("usage-panel").is_none());
    rt.update(|s, _| s.home.toggle_usage());
    rt.frame(0.);
    assert!(rt.find("usage-panel").is_some());
    press(&mut rt, "Tokens");
    assert!(rt.state.home.usage.tab == Tab::Tokens);
    wait(&mut rt, |m| m.usage.spend.is_some())?;
    assert!(rt.a11y_json().contains("Input 1200"));
    press(&mut rt, "usage-environment");
    press(&mut rt, "usage-option-Second");
    assert!(rt.a11y_json().contains("Input 900"));
    assert!(rt.a11y_json().contains("Includes closed chats"));
    press(&mut rt, "usage-provider");
    press(&mut rt, "usage-option-Closed chats");
    assert!(rt.a11y_json().contains("Input 300"));
    press(&mut rt, "Cost");
    assert!(rt.a11y_json().contains("$3.00"));
    press(&mut rt, "Tokens");
    press(&mut rt, "usage-provider");
    press(&mut rt, "usage-option-Codex");
    assert!(rt.a11y_json().contains("Input 600"));
    press(&mut rt, "Cost");
    assert!(rt.a11y_json().contains("$6.00"));
    let expiry = rt.state.home.usage.expires.ok_or("no cache deadline")?;
    press(&mut rt, "Close usage");
    rt.update(|s, _| s.home.toggle_usage());
    rt.frame(0.);
    assert!(rt.a11y_json().contains("$6.00"));
    rt.update(|s, tx| {
        assert!(!s.home.sync_usage(tx));
        assert_eq!(s.home.usage.expires, Some(expiry));
    });
    press(&mut rt, "Refresh usage");
    assert!(rt.a11y_json().contains("$6.00"));
    wait(&mut rt, |m| m.usage.expires.is_some_and(|t| t > expiry))?;
    assert!(rt.a11y_json().contains("$6.00"));
    Ok(())
}

#[test]
fn refresh_finishes_while_hidden_and_keeps_last_report_on_error(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut state = State::default();
    let panel = &mut state.home.usage;
    panel.tab = Tab::Tokens;
    let (send, receive) = std::sync::mpsc::channel();
    panel.request = Load::Pending(receive);
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    send.send(Ok(Vec::new())).map_err(|_| "no receiver")?;
    rt.update(|s, tx| {
        assert!(!s.home.sync_usage(tx));
        assert!(s.home.usage.spend.is_some());
        s.home.toggle_usage();
        assert!(!s.home.sync_usage(tx));
        s.home.usage.expires = Some(Instant::now());
        assert!(s.home.sync_usage(tx));
    });
    rt.frame(0.);
    let labels = rt.a11y_json();
    assert!(labels.contains("Showing the last report"));
    assert!(labels.contains("No chat usage recorded"));
    Ok(())
}

#[test]
fn large_usage_reports_only_mount_visible_comparisons() {
    const ROWS: usize = 4000;
    let mut state = State::default();
    state.home.set_test_profile(Profile::default());
    state.home.toggle_usage();
    state.home.usage.tab = Tab::Tokens;
    state.home.usage.spend = Some(
        (0..ROWS)
            .map(|i| {
                let mut spent = krad_domain::Spend::default();
                spent.tokens.input = 1;
                SpendRow {
                    environment: format!("workspace-{i}"),
                    source: SpendSource::Closed,
                    spent,
                }
            })
            .collect(),
    );
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.frame(0.);
    assert!(rt.a11y_json().contains("Input 4000"));
    assert!(rt.find("usage-entry-0").is_some());
    assert!(rt.find("usage-entry-120").is_none());
    let (x, y) = rt.find("usage-entry-0").unwrap_or_default();
    for _ in 0..12 {
        rt.wheel(x, y, -200.);
        rt.frame(1. / 60.);
    }
    assert!(rt.find("usage-entry-0").is_none());
    assert!(rt.find("usage-entry-3999").is_none());
}
