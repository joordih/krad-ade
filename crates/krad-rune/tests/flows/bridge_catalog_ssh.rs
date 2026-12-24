use super::*;
use crate::{
    runtime::bridge::{composer::Fold, tests::setup, Bridge, Update},
    runtime::profile::Profile,
    test_support::press,
    Page, State, WINDOW,
};
use krad_domain::{AgentPreset, EnvironmentData, Host, HostPlatform, TerminalId};
use krad_protocol::{EventKind, LoginEnv};
use rune::{Env, Runtime};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

fn connected() -> HostState {
    HostState::Connected {
        platform: HostPlatform::LinuxX86_64,
        home: None,
        login_env: LoginEnv::Read,
    }
}

#[test]
fn saved_chat_waits_for_explicit_connection_and_retries_after_disconnect() -> Result {
    let name = EnvironmentName::new("remote".into());
    let mut data = EnvironmentData::empty(name.clone());
    data.host = Host::Ssh {
        destination: "example.invalid".parse()?,
    };
    data.nodes.push(serde_json::from_str(
        r#"{"id":7,"title":"Remote","kind":"Chat","state":"Idle","harness":"ClaudeCode"}"#,
    )?);
    let mut fold = Fold::default();
    fold.environments.push(data.clone());
    let (mut bridge, requests, updates) = setup();
    bridge.active = None;
    bridge.summary = None;
    bridge.composer.replace(fold.catalog(), None);
    let mut state = State::default();
    state.home.set_test_profile(Profile {
        environments: vec![Environment::from(data)],
        ..Profile::default()
    });
    state.home.navigate(Page::Session);
    state.home.bridge = bridge;
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.frame(0.);
    assert!(rt.find("Connect via SSH").is_some());
    assert!(requests.try_recv().is_err());
    press(&mut rt, "Connect via SSH");
    assert!(
        matches!(requests.try_recv(),Ok(Request::Connect(HostCommand::Show { environment })) if environment == name)
    );
    let mut transition = |rt: &mut Runtime<State>, state| {
        fold.event(EventKind::HostChanged {
            environment: name.clone(),
            state,
        });
        assert!(updates
            .send(Update::Composer(Box::new(fold.catalog())))
            .is_ok());
        for _ in 0..2 {
            rt.update(|s, tx| {
                s.home.poll(tx);
            });
            rt.frame(0.02);
        }
    };
    transition(&mut rt, HostState::Connecting);
    assert!(rt.find("Connect via SSH").is_none());
    assert!(!requests
        .try_iter()
        .any(|r| matches!(r, Request::Select(Some(_)))));
    transition(&mut rt, connected());
    assert!(rt.find("session-ssh").is_none());
    assert!(requests.try_iter().any(|r| matches!(r, Request::Select(Some(k)) if k.environment == name && k.terminal == TerminalId(7))));
    rt.state.home.chat.restore_draft("pending".into());
    transition(&mut rt, HostState::Disconnected);
    assert!(requests
        .try_iter()
        .any(|r| matches!(r, Request::Select(None))));
    press(&mut rt, "Reconnect via SSH");
    assert!(
        matches!(requests.try_recv(),Ok(Request::Connect(HostCommand::Reconnect { environment })) if environment == name)
    );
    transition(&mut rt, connected());
    assert_eq!(rt.state.home.chat.draft_text(), "pending");
    Ok(())
}

#[test]
fn stale_and_offline_workspaces_never_offer_connection() -> Result {
    let (mut bridge, requests, _updates) = setup();
    let mut fold = Fold::default();
    let mut data = EnvironmentData::empty(EnvironmentName::new("remote".into()));
    data.host = Host::Ssh {
        destination: "other.invalid".parse()?,
    };
    fold.environments.push(data.clone());
    bridge.composer.replace(fold.catalog(), None);
    let mut env = Environment::from(data);
    env.host = "old.invalid".into();
    assert!(bridge.ssh_state(&env).is_none());
    bridge.connect_ssh(&env);
    env.host = "other.invalid".into();
    bridge.connected = false;
    assert!(bridge.ssh_state(&env).is_none());
    bridge.connect_ssh(&env);
    assert!(requests.try_recv().is_err());
    Ok(())
}

#[test]
fn home_lists_only_models_on_the_connected_host() -> Result {
    use krad_domain::{AgentPreset, ModelOffer};
    use krad_protocol::{HarnessSpot, ListedModels};
    let name = EnvironmentName::new("remote".into());
    let mut data = EnvironmentData::empty(name.clone());
    data.host = Host::Ssh {
        destination: "example.invalid".parse()?,
    };
    let host = data.host.clone();
    let mut fold = Fold::default();
    fold.environments.push(data);
    let harness = AgentPreset::ClaudeCode;
    let list = |host, value: &str| ListedModels {
        host,
        harness,
        models: vec![ModelOffer {
            value: value.into(),
            ..Default::default()
        }],
    };
    fold.list(list(Host::Local, "local"));
    let (mut bridge, requests, _updates) = setup();
    bridge.composer.replace(fold.catalog(), None);
    bridge.request_workspace_models("remote".into(), harness);
    assert!(requests.try_recv().is_err());
    assert_eq!(bridge.workspace_models("remote", harness).0, []);
    fold.event(EventKind::HostChanged {
        environment: name.clone(),
        state: connected(),
    });
    bridge.composer.replace(fold.catalog(), None);
    bridge.request_workspace_models("remote".into(), harness);
    assert!(requests.try_recv().is_err());
    fold.event(EventKind::HostAgentsFound {
        environment: name.clone(),
        host: host.clone(),
        agents: vec![harness],
    });
    bridge.composer.replace(fold.catalog(), None);
    for _ in 0..2 {
        bridge.request_workspace_models("remote".into(), harness);
    }
    assert!(
        matches!(requests.try_recv(),Ok(Request::Models(spot, key)) if spot==HarnessSpot::at(name,None) && key==(host.clone(),harness))
    );
    assert!(requests.try_recv().is_err());
    fold.list(list(host, "remote-model"));
    bridge.composer.replace(fold.catalog(), None);
    assert_eq!(
        bridge.workspace_models("remote", harness).0[0].value,
        "remote-model"
    );
    assert_eq!(bridge.local_models(harness)[0].value, "local");
    Ok(())
}

#[test]
fn ssh_terminal_subscribes_only_while_visible_and_connected() -> Result {
    let name = EnvironmentName::new("remote".into());
    let mut data = EnvironmentData::empty(name.clone());
    data.host = Host::Ssh {
        destination: "example.invalid".parse()?,
    };
    let root = std::env::temp_dir().join("remote-project-only");
    let group = data.add_group(root.clone(), None);
    data.new_session(Some(group), krad_domain::SessionSpec::default());
    let id = TerminalId(7);
    let mut node: krad_domain::TerminalNode =
        serde_json::from_str(r#"{"id":7,"title":"Shell","kind":"Terminal","state":"Idle"}"#)?;
    node.group = Some(group);
    data.nodes.push(node);
    data.place_terminal(id, None);
    let mut fold = Fold::default();
    fold.environments.push(data.clone());
    let (mut bridge, requests, updates) = setup();
    bridge.active = None;
    bridge.summary = None;
    bridge.composer.replace(fold.catalog(), None);
    let mut state = State::default();
    state.home.set_test_profile(Profile {
        environments: vec![Environment::from(data.clone())],
        ..Profile::default()
    });
    state.home.navigate(Page::Session);
    state.home.bridge = bridge;
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    let mut transition = |rt: &mut Runtime<State>, state| {
        fold.event(EventKind::HostChanged {
            environment: name.clone(),
            state,
        });
        assert!(updates
            .send(Update::Composer(Box::new(fold.catalog())))
            .is_ok());
        for _ in 0..2 {
            rt.update(|s, tx| {
                s.home.poll(tx);
            });
            rt.frame(0.02);
        }
    };
    transition(&mut rt, HostState::Connecting);
    assert!(!requests
        .try_iter()
        .any(|r| matches!(r, Request::Terminal(_))));
    transition(&mut rt, connected());
    let query = requests
        .try_iter()
        .find_map(|r| {
            if let Request::Terminal(q) = r {
                Some(q)
            } else {
                None
            }
        })
        .ok_or("missing shell")?;
    assert_eq!(query.target.root, root);
    assert!(query.target.valid(&data));
    assert!(query.input.try_recv().is_err());
    data.host = Host::Local;
    assert!(!query.target.valid(&data));
    transition(&mut rt, HostState::Disconnected);
    assert!(matches!(
        query.input.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Disconnected)
    ));
    rt.state.home.navigate(Page::NewChat);
    rt.frame(0.02);
    transition(&mut rt, connected());
    assert!(!requests
        .try_iter()
        .any(|r| matches!(r, Request::Terminal(_))));
    Ok(())
}

#[test]
fn notes_request_files_only_while_visible_and_drop_access_on_disconnect() -> Result {
    check_file_access(Page::Notes)
}

#[test]
fn editor_requests_files_only_while_visible_and_drops_access_on_disconnect() -> Result {
    check_file_access(Page::Editor)
}

fn check_file_access(page: Page) -> Result {
    let name = EnvironmentName::new("remote".into());
    let mut data = EnvironmentData::empty(name.clone());
    data.host = Host::Ssh {
        destination: "example.invalid".parse()?,
    };
    data.add_group(std::env::temp_dir().join("remote-project"), None);
    let mut fold = Fold::default();
    fold.environments.push(data.clone());
    let (mut bridge, requests, updates) = setup();
    bridge.active = None;
    bridge.summary = None;
    bridge.composer.replace(fold.catalog(), None);
    let mut state = State::default();
    state.home.set_test_profile(Profile {
        environments: vec![Environment::from(data)],
        ..Profile::default()
    });
    state.home.bridge = bridge;
    state.home.navigate(page);
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    let mut transition = |rt: &mut Runtime<State>, state| {
        fold.event(EventKind::HostChanged {
            environment: name.clone(),
            state,
        });
        assert!(updates
            .send(Update::Composer(Box::new(fold.catalog())))
            .is_ok());
        for _ in 0..2 {
            rt.update(|s, tx| {
                s.home.poll(tx);
            });
            rt.frame(0.02);
        }
        requests
            .try_iter()
            .filter(|r| matches!(r, Request::ProjectFiles(_)))
            .count()
    };
    assert_eq!(transition(&mut rt, HostState::NotShown), 0);
    assert!(rt.find("Connect via SSH").is_some());
    rt.state.home.navigate(Page::NewChat);
    assert_eq!(transition(&mut rt, connected()), 0);
    rt.state.home.navigate(page);
    assert_eq!(transition(&mut rt, connected()), 1);
    assert_eq!(transition(&mut rt, connected()), 0);
    press(&mut rt, "Retry file access");
    assert_eq!(transition(&mut rt, connected()), 1);
    assert_eq!(transition(&mut rt, HostState::Disconnected), 0);
    assert!(rt.find("Reconnect via SSH").is_some());
    assert!(rt.state.home.notes().is_none());
    assert_eq!(transition(&mut rt, connected()), 1);
    rt.state.home.navigate(Page::NewChat);
    assert_eq!(transition(&mut rt, HostState::Disconnected), 0);
    assert_eq!(transition(&mut rt, connected()), 0);
    rt.update(crate::shell::commands::open_palette);
    rt.update(|s, tx| {
        crate::shell::commands::poll(s, tx);
    });
    assert_eq!(transition(&mut rt, connected()), 0);
    rt.update(|s, tx| {
        s.palette.query.replace_text("remote.rs");
        s.palette.reset_selection();
        crate::shell::commands::poll(s, tx);
    });
    assert_eq!(transition(&mut rt, connected()), 1);
    rt.update(|s, tx| s.palette.cancel(tx));
    assert_eq!(transition(&mut rt, HostState::Disconnected), 0);
    assert!(rt.state.home.project_files().is_none());
    Ok(())
}

#[test]
fn remote_changes_wait_for_panel_and_disconnect_discards_the_visible_diff() -> Result {
    let name = EnvironmentName::new("remote".into());
    let mut data = EnvironmentData::empty(name.clone());
    data.host = Host::Ssh {
        destination: "example.invalid".parse()?,
    };
    let root = std::env::temp_dir().join("remote-project");
    let group = data.add_group(root, None);
    data.new_session(Some(group), krad_domain::SessionSpec::default());
    let mut node: krad_domain::TerminalNode = serde_json::from_str(
        r#"{"id":7,"title":"Chat","kind":"Chat","state":"Idle","harness":"ClaudeCode"}"#,
    )?;
    node.group = Some(group);
    data.nodes.push(node);
    data.place_terminal(TerminalId(7), None);
    let mut fold = Fold::default();
    fold.environments.push(data.clone());
    let (mut bridge, requests, updates) = setup();
    bridge.active = None;
    bridge.summary = None;
    bridge.composer.replace(fold.catalog(), None);
    let mut state = State::default();
    state.home.set_test_profile(Profile {
        environments: vec![Environment::from(data)],
        ..Profile::default()
    });
    state.home.navigate(Page::Session);
    state.home.bridge = bridge;
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    let mut transition = |rt: &mut Runtime<State>, state| {
        fold.event(EventKind::HostChanged {
            environment: name.clone(),
            state,
        });
        assert!(updates
            .send(Update::Composer(Box::new(fold.catalog())))
            .is_ok());
        for _ in 0..2 {
            rt.update(|s, tx| {
                s.home.poll(tx);
            });
            rt.frame(0.02);
        }
        requests
            .try_iter()
            .filter(|r| matches!(r, Request::ProjectFiles(_)))
            .count()
    };
    assert_eq!(transition(&mut rt, connected()), 0);
    press(&mut rt, "session-overflow");
    press(&mut rt, "session-menu-changes");
    assert_eq!(transition(&mut rt, connected()), 1);
    let diff =
        "diff --git a/main.rs b/main.rs\n--- a/main.rs\n+++ b/main.rs\n@@ -1 +1 @@\n-old\n+new\n";
    rt.update(|s, _| {
        s.home
            .detail
            .changes
            .set_patches(Ok(krad_domain::parse_patch(diff)));
    });
    rt.frame(0.02);
    assert!(rt.find("session-diff-file-0").is_some());
    assert!(rt.find("Mark reviewed").is_none());
    assert_eq!(transition(&mut rt, HostState::Disconnected), 0);
    assert!(rt.state.home.detail.changes.selected_path().is_none());
    assert!(rt.find("session-diff-file-0").is_none());
    assert!(rt.find("Reconnect via SSH").is_some());
    press(&mut rt, "Terminal");
    assert!(rt.state.home.detail.terminal_tab());
    assert_eq!(transition(&mut rt, connected()), 0);
    press(&mut rt, "Files changed");
    assert_eq!(transition(&mut rt, connected()), 1);
    Ok(())
}

#[test]
fn a_shown_wsl_workspace_connects_by_itself_once_and_offers_a_retry() -> Result {
    rune::ensure_el_hooks();
    let name = EnvironmentName::new("linux".into());
    let mut data = EnvironmentData::empty(name.clone());
    data.host = Host::Wsl {
        distro: "Ubuntu".parse()?,
    };
    data.add_group("/home/dev/api".into(), None);
    let mut fold = Fold::default();
    fold.environments.push(data.clone());
    let (mut bridge, requests, updates) = setup();
    bridge.active = None;
    bridge.summary = None;
    bridge.composer.replace(fold.catalog(), None);
    let mut state = State::default();
    state.home.set_test_profile(Profile {
        environments: vec![Environment::from(data)],
        ..Profile::default()
    });
    state.home.navigate(Page::NewChat);
    state.home.bridge = bridge;
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_strict_keys(true);
    let mut transition = |rt: &mut Runtime<State>, state| {
        fold.event(EventKind::HostChanged {
            environment: name.clone(),
            state,
        });
        assert!(updates
            .send(Update::Composer(Box::new(fold.catalog())))
            .is_ok());
        for _ in 0..2 {
            rt.update(|s, tx| {
                s.home.poll(tx);
            });
            rt.frame(0.02);
        }
    };
    let connections = || {
        requests
            .try_iter()
            .filter(|request| matches!(request, Request::Connect(_)))
            .count()
    };
    transition(&mut rt, HostState::NotShown);
    assert_eq!(connections(), 1);
    transition(&mut rt, connected());
    assert!(rt.find("session-ssh").is_none());
    transition(&mut rt, HostState::Disconnected);
    assert_eq!(connections(), 0);
    assert!(rt.find("Reconnect via SSH").is_none());
    press(&mut rt, "Reconnect to WSL");
    assert_eq!(connections(), 1);
    Ok(())
}

#[test]
fn an_agent_installed_after_connecting_is_looked_for_once_and_then_lists_its_models() -> Result {
    let name = EnvironmentName::new("linux".into());
    let host = Host::Wsl {
        distro: "Ubuntu".parse()?,
    };
    let mut data = EnvironmentData::empty(name.clone());
    data.host = host.clone();
    let mut fold = Fold::default();
    fold.environments.push(data);
    fold.event(EventKind::HostChanged {
        environment: name.clone(),
        state: connected(),
    });
    let (mut bridge, requests, _updates) = setup();
    let mut show = |bridge: &mut Bridge, agents: Vec<AgentPreset>| {
        fold.event(EventKind::HostAgentsFound {
            environment: name.clone(),
            host: host.clone(),
            agents,
        });
        bridge.composer.replace(fold.catalog(), None);
        for _ in 0..2 {
            bridge.request_workspace_models("linux".into(), AgentPreset::Codex);
        }
        requests.try_iter().collect::<Vec<_>>()
    };
    let missing = show(&mut bridge, vec![AgentPreset::ClaudeCode]);
    assert!(matches!(
        missing.as_slice(),
        [Request::Connect(HostCommand::DetectAgents { environment })]
            if environment.as_str() == "linux"
    ));
    let installed = show(&mut bridge, vec![AgentPreset::Codex]);
    assert!(matches!(
        installed.as_slice(),
        [Request::Models(_, (_, AgentPreset::Codex))]
    ));
    Ok(())
}
