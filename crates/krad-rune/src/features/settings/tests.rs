use super::{
    harnesses::{cli_status, gateway_status, integration_labels},
    *,
};
use adapter::{Loaded, Update};
use krad_domain::{
    AppearanceMode, AttentionSound, HarnessVersion, IconSet, Switch, ThemeAppearance, ThemeId,
    WindowMaterial,
};
use rune::{Env, Runtime};

fn live(settings: Settings) -> Model {
    let mut model = Model::from_settings(Settings::default());
    model.pending.clear();
    model.apply(Update::Loaded(Box::new(Loaded {
        runners: krad_protocol::RunnersSnapshot::default(),
        settings,
        health: Vec::new(),
        gateway: GatewayState::Unset,
        models: Vec::new(),
        agents: Vec::new(),
    })));
    model
}

#[test]
fn minimap_command_never_submits_unrelated_drafts_or_repeats_a_pending_save() {
    let mut model = live(Settings::default());
    model.toggle_quiet_hours();
    let draft = model.settings.clone();
    model.toggle_minimap();
    assert_eq!(model.settings, draft);
    assert_eq!(model.take_action(), None);
    model.discard();
    let mut expected = model.applied().clone();
    expected.editor.minimap = expected.editor.minimap.toggled();
    model.toggle_minimap();
    model.toggle_minimap();
    assert_eq!(model.take_action(), Some(Action::Save(Box::new(expected))));
    assert_eq!(model.take_action(), None);
    model.set_read_only("offline");
    model.toggle_minimap();
    assert_eq!(model.take_action(), None);
}

fn auth_shown(agent: AcpAgentId, auth: krad_protocol::AcpAuthListing) -> Update {
    Update::AcpAuth(krad_protocol::AcpAuthShown {
        host: Host::Local,
        agent,
        auth,
    })
}

fn checked(harness: AgentPreset, check: HarnessCheck) -> Update {
    Update::Health(HarnessChecked {
        place: HealthPlace::ThisComputer,
        harness,
        check,
    })
}

fn render_section(model: Model) -> Runtime<Model> {
    let mut rt = Runtime::new(
        model,
        |m, _| view(m),
        crate::WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

#[test]
fn saved_settings_filter_section_names_and_hide_private_configuration() {
    let mut settings = Settings {
        appearance: AppearanceMode::Dark,
        ..Settings::default()
    };
    settings.gitlab.host = "private-host".into();
    settings
        .harness_commands
        .insert(AgentPreset::Codex, "private-command".into());
    let mut model = Model::from_settings(settings);
    assert_eq!(visible(&model).len(), 17);
    assert_eq!(model.sections[NOTIFICATIONS].name, "Notifications");
    assert!(model
        .sections
        .iter()
        .flat_map(|section| &section.rows)
        .all(|row| !row.value.contains("private-")));
    model.query = TextEdit::new(" code FONT ");
    let matches = visible(&model);
    assert_eq!(matches.len(), 1);
    let section = &model.sections[matches[0]];
    assert_eq!(section.name, "Appearance");
    assert!(section
        .rows
        .iter()
        .any(|row| row.title == "Appearance" && row.value == "Dark"));
    model.query = TextEdit::new("No such setting");
    assert_eq!(visible(&model), Vec::<usize>::new());
}

#[test]
fn model_actions_and_external_updates_work_end_to_end() {
    let mut model = live(Settings::default());
    assert_eq!(model.take_action(), None);
    model.apply_theme(ThemeAppearance::Dark, ThemeId("krad-forest".into()));
    assert_eq!(model.settings.appearance, AppearanceMode::Dark);
    assert_eq!(
        model.settings.theme_selection(None).dark,
        ThemeId("krad-forest".into())
    );

    model.step_code_font_size(1);
    assert_eq!(
        model.settings.editor_font.size.map(FontSize::points),
        Some(14)
    );

    model.choose_font(fonts::Zone::Interface, Some("SF Pro".into()));
    assert_eq!(
        model.settings.interface_font.family.as_deref(),
        Some("SF Pro")
    );

    model.quiet_start = TextEdit::new("21:30");
    model.update_quiet_start();
    assert_eq!(
        model.settings.attention.quiet_hours.start.to_string(),
        "21:30"
    );
    assert_eq!(model.take_action(), None);
    model.request_apply();
    assert_eq!(
        model.take_action(),
        Some(Action::Save(Box::new(model.settings.clone())))
    );
    model.choose_font(
        fonts::Zone::Interface,
        Some("Changed while applying".into()),
    );
    assert_eq!(
        model.settings.interface_font.family.as_deref(),
        Some("SF Pro")
    );

    model.request_health_check();
    assert_eq!(
        model.take_action(),
        Some(Action::CheckHealth(HarnessSpot::default()))
    );
    model.apply(checked(
        AgentPreset::ClaudeCode,
        HarnessCheck::Done(HarnessHealth::Found {
            version: Some(HarnessVersion::new(2, 4, 1)),
            sign_in: SignIn::SignedIn,
        }),
    ));
    assert!(!model.checking_health);
    let status = cli_status(&model, AgentPreset::ClaudeCode);
    assert_eq!(status.state, "Ready");
    assert!(status.detail.contains("v2.4.1"));

    model.request_gateway_check();
    assert_eq!(model.take_action(), Some(Action::CheckGateway(None)));
    model.apply(Update::Gateway(GatewayState::Failed {
        has_key: false,
        error: "refused".into(),
    }));
    assert_eq!(gateway_status(&model).state, "Unreachable");

    model.request_install_integration();
    assert_eq!(model.take_action(), Some(Action::InstallIntegration));
    model.request_install_integration();
    assert_eq!(model.take_action(), None);
    model.apply(Update::Integration(Integration::Current));
    assert_eq!(integration_labels(&model.integration).0, "Reinstall");
}

#[test]
fn failed_write_offers_retry_without_a_redundant_discard() {
    let mut model = live(Settings::default());
    model.mutate(|settings| settings.appearance = AppearanceMode::Dark);
    model.request_apply();
    let echoed = Box::new(model.settings.clone());
    model.apply(Update::Changed(echoed.clone()));
    model.apply(Update::NotSaved("denied".into()));
    let mut rt = render_section(model);
    assert!(rt.find("settings-apply").is_some());
    assert!(rt.find("settings-discard").is_none());
    assert!(rt.find("settings-problem").is_some());
    rt.update(move |m, _| {
        m.request_apply();
        m.apply(Update::Saved(echoed.clone()));
    });
    rt.frame(1. / 60.);
    assert!(rt.find("settings-apply").is_none());
    assert!(rt.find("settings-problem").is_none());
}

#[test]
fn every_section_renders_with_strict_keys_and_fixed_sidebar() {
    let mut settings = Settings {
        appearance: AppearanceMode::Dark,
        window_material: WindowMaterial::Glass,
        ..Settings::default()
    };
    settings.attention.rules.permissions.sound = AttentionSound::Pop;
    let mut model = live(settings);
    model.apply(checked(
        AgentPreset::ClaudeCode,
        HarnessCheck::Done(HarnessHealth::Found {
            version: Some(HarnessVersion::new(2, 4, 1)),
            sign_in: SignIn::SignedIn,
        }),
    ));
    model.apply(checked(
        AgentPreset::Codex,
        HarnessCheck::Done(HarnessHealth::Found {
            version: Some(HarnessVersion::new(0, 30, 0)),
            sign_in: SignIn::SignedIn,
        }),
    ));
    model.apply(checked(AgentPreset::Opencode, HarnessCheck::Checking));
    model.apply(Update::Gateway(GatewayState::Failed {
        has_key: false,
        error: "refused".into(),
    }));
    model.mutate(|settings| settings.copy_mode = krad_domain::CopyMode::Both);
    let mut rt = render_section(model);
    assert!(rt.find("settings-apply").is_some());
    assert!(rt.find("settings-discard").is_some());
    for index in 0..rt.state.sections.len() {
        rt.update(|m, _| m.selected = index);
        rt.frame(1. / 60.);
        assert!(rt.find("back-to-app").is_some(), "section {index}");
        assert!(rt.find("settings-search").is_some(), "section {index}");
        assert!(rt.find("settings-highlight").is_some(), "section {index}");
    }
    rt.update(|m, _| {
        m.themes = themes::Browser::loaded();
        m.selected = APPEARANCE;
    });
    rt.frame(1. / 60.);
    for theme in ["krad-dark", "krad-dusk", "krad-forest", "krad-light"] {
        assert!(rt.find(&format!("theme-{theme}")).is_some());
    }
    assert!(rt.find("pref-ui-font").is_some());
    assert!(rt.find("pref-code-font").is_some());
    assert!(rt.find("code-font-dec").is_some());
    assert!(rt.find("code-font-inc").is_some());
    let scale = |rt: &Runtime<Model>| rt.state.settings.theme_tuning.interface_scale.percent();
    assert_eq!(scale(&rt), 100);
    rt.update(|m, _| m.step_interface_scale(1));
    assert_eq!(scale(&rt), 110);
    rt.update(|m, _| m.step_interface_scale(-1));
    assert_eq!(scale(&rt), 100);
    assert!(rt.find("interface-scale-dec").is_some());
    assert!(rt.find("interface-scale-inc").is_some());
    rt.update(|m, _| m.selected = HARNESSES);
    rt.frame(1. / 60.);
    for i in [0, 1, 3] {
        assert!(rt.find(&format!("harness-action-{i}")).is_some());
    }
    assert!(rt.find("harness-action-2").is_none());
    assert!(rt.find("agent-integration-action").is_some());
    rt.update(|m, _| m.selected = NOTIFICATIONS);
    rt.frame(1. / 60.);
    assert!(rt.find("pref-permissions").is_some());
    assert!(rt.find("pref-finished").is_some());
    assert!(rt.find("quiet-start").is_some());
    assert!(rt.find("quiet-end").is_some());
    assert!(rt.find("quiet-hours-toggle").is_some());
    assert!(rt.find("pref-sound").is_some());
    #[cfg(target_os = "macos")]
    assert!(rt.find("pref-dock-badge").is_some());
}

#[test]
fn cycles_update_notification_rules_cleanly() {
    let mut settings = Settings::default();
    assert_eq!(permissions_label(&settings), "Notification");
    cycle_permissions(&mut settings);
    assert_eq!(permissions_label(&settings), "Notification and sound");
    assert_eq!(
        settings.attention.rules.permissions.sound,
        AttentionSound::Pop
    );
    cycle_permissions(&mut settings);
    assert_eq!(permissions_label(&settings), "Off");
    assert_eq!(settings.attention.rules.permissions.notify, Switch::Off);
    cycle_permissions(&mut settings);
    assert_eq!(permissions_label(&settings), "Notification");

    assert_eq!(finished_label(&settings), "Notification");
    cycle_finished(&mut settings);
    assert_eq!(finished_label(&settings), "Notification and sound");
    cycle_finished(&mut settings);
    assert_eq!(finished_label(&settings), "Off");
    cycle_finished(&mut settings);
    assert_eq!(finished_label(&settings), "Notification");
}

#[test]
fn health_and_gateway_states_hide_private_paths_and_errors() {
    let mut model = live(Settings::default());
    model.apply(checked(
        AgentPreset::ClaudeCode,
        HarnessCheck::Done(HarnessHealth::OffPath {
            program: std::path::PathBuf::from("/Users/private-user/.local/bin/claude"),
        }),
    ));
    model.apply(checked(
        AgentPreset::Codex,
        HarnessCheck::Done(HarnessHealth::Found {
            version: Some(HarnessVersion::new(0, 10, 0)),
            sign_in: SignIn::SignedIn,
        }),
    ));
    model.apply(checked(
        AgentPreset::Opencode,
        HarnessCheck::Done(HarnessHealth::Missing),
    ));
    let claude = cli_status(&model, AgentPreset::ClaudeCode);
    assert_eq!(claude.state, "Unreachable");
    assert!(!claude.detail.contains("private-user"));
    let codex = cli_status(&model, AgentPreset::Codex);
    assert_eq!(codex.state, "Update available");
    assert_eq!(codex.action, Some(("Update", true)));
    let opencode = cli_status(&model, AgentPreset::Opencode);
    assert_eq!(opencode.state, "Unreachable");

    model.apply(Update::Gateway(GatewayState::Failed {
        has_key: true,
        error: "https://private-gateway.internal:8317 refused".into(),
    }));
    let gw = gateway_status(&model);
    assert_eq!(gw.state, "Unreachable");
    assert!(!gw.detail.contains("private-gateway"));

    model.apply(Update::Gateway(GatewayState::Ready {
        place: krad_domain::LoginPlace::Keyring,
        models: Vec::new(),
    }));
    assert_eq!(gateway_status(&model).state, "Ready");
}

#[test]
fn arcade_switch_is_enabled_for_legacy_profiles_and_saved_through_the_runtime(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut model = live(serde_json::from_str("{}")?);
    let control = model
        .sections
        .iter()
        .flat_map(|section| &section.rows)
        .find(|row| row.title == "Arcade")
        .ok_or("missing arcade switch")?
        .control;
    let Control::Toggle { on: true, action } = control else {
        return Err("arcade must be enabled by default".into());
    };
    model.mutate(action);
    model.request_apply();
    let Some(Action::Save(settings)) = model.take_action() else {
        return Err("missing settings save".into());
    };
    assert!(model.applied().arcade.is_visible());
    let saved: Settings = serde_json::from_str(&serde_json::to_string(&settings)?)?;
    assert!(!saved.arcade.is_visible());
    model.apply(Update::Saved(Box::new(saved)));
    assert!(!model.applied().arcade.is_visible());
    Ok(())
}

#[test]
fn loading_with_a_filtered_section_requests_only_its_catalog() {
    let mut model = Model::from_settings(Settings::default());
    model.pending.clear();
    model.query = TextEdit::new("Harnesses");
    let settings = Settings {
        default_harness: AgentPreset::ClaudeCode,
        ..Settings::default()
    };
    let loaded = || {
        Update::Loaded(Box::new(Loaded {
            runners: krad_protocol::RunnersSnapshot::default(),
            settings: settings.clone(),
            health: Vec::new(),
            gateway: GatewayState::Unset,
            models: Vec::new(),
            agents: Vec::new(),
        }))
    };
    model.apply(loaded());
    assert_eq!(model.take_action(), Some(Action::IntegrationStatus));
    assert_eq!(
        model.take_action(),
        Some(Action::ListModels(
            HarnessSpot::default(),
            AgentPreset::ClaudeCode
        ))
    );
    for agent in settings.acp.all_agents() {
        assert_eq!(
            model.take_action(),
            Some(Action::AcpAuthStatus {
                spot: HarnessSpot::default(),
                agent: agent.id
            })
        );
        assert_eq!(model.take_action(), None);
        model.apply(auth_shown(
            agent.id,
            krad_protocol::AcpAuthListing::NotInstalled,
        ));
        assert_eq!(model.take_action(), None);
        model.apply(Update::AcpAuthAnswered(
            HarnessSpot::default(),
            agent.id,
            None,
        ));
    }
    assert_eq!(model.take_action(), None);
    model.selected = HARNESSES;
    model.query = TextEdit::new("Appearance");
    model.apply(loaded());
    assert_eq!(model.take_action(), None);
}

#[test]
fn acp_agents_load_status_only_when_their_page_is_open_and_sign_out_asks_first(
) -> Result<(), Box<dyn std::error::Error>> {
    use krad_domain::{AcpAuthState, AcpAuthStatus};
    use krad_protocol::AcpAuthListing;

    let mut model = live(Settings::default());
    assert_eq!(model.take_action(), None);
    model.select(HARNESSES);
    let mut asked = Vec::new();
    loop {
        let mut advanced = false;
        while let Some(action) = model.take_action() {
            if let Action::AcpAuthStatus { agent, .. } = action {
                asked.push(agent);
                assert_eq!(model.take_action(), None);
                model.apply(auth_shown(
                    agent,
                    krad_protocol::AcpAuthListing::NotInstalled,
                ));
                assert_eq!(model.take_action(), None);
                model.apply(Update::AcpAuthAnswered(HarnessSpot::default(), agent, None));
                advanced = true;
                break;
            }
        }
        if !advanced {
            break;
        }
    }
    let all: Vec<_> = model
        .settings
        .acp
        .all_agents()
        .into_iter()
        .map(|agent| agent.id)
        .collect();
    assert_eq!(asked, all);
    model.section_changed();
    assert_eq!(model.take_action(), None);

    let id: krad_domain::AcpAgentId = "claude-code-acp".parse()?;
    model.apply(auth_shown(
        id,
        AcpAuthListing::Read {
            status: Some(AcpAuthStatus {
                state: AcpAuthState::Authenticated,
                accounts: vec![krad_domain::AcpAccount {
                    label: "Claude Max".to_owned(),
                    description: None,
                    active: Some(true),
                    name: None,
                    email: None,
                    organization: None,
                }],
            }),
            can_logout: true,
        },
    ));
    model.selected = HARNESSES;
    let mut state = crate::app::State::default();
    state.home.settings = crate::ui::Load::Ready(model);
    let mut rt = Runtime::new(
        state,
        |s, _| s.home.settings_ref().map_or_else(rune::el, view),
        crate::WINDOW,
        Env::new(true, 1.),
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    let press = |rt: &mut Runtime<crate::app::State>, key: &str| {
        let (x, y) = rt
            .find(key)
            .unwrap_or_else(|| unreachable!("missing {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1. / 60.);
    };
    assert!(rt.find("acp-claude-code-acp").is_some());
    assert!(rt.find("acp-logout-claude-code-acp").is_some());
    let shown = rt.a11y_json();
    assert!(shown.contains("Signed in"), "{shown}");
    assert!(shown.contains("Claude Max"), "{shown}");
    press(&mut rt, "acp-logout-claude-code-acp");
    assert!(rt.find("acp-logout-confirm-claude-code-acp").is_some());
    let shown = rt.a11y_json();
    assert!(
        shown.contains("Running chats of this agent may stop working."),
        "{shown}"
    );
    assert!(rt.find("acp-logout-cancel-claude-code-acp").is_some());
    press(&mut rt, "acp-logout-confirm-claude-code-acp");
    let mut logout = None;
    rt.update(|s, _| {
        edit_settings(s, |m| {
            while let Some(action) = m.take_action() {
                if let Action::AcpLogout { agent, .. } = action {
                    logout = Some(agent);
                }
            }
        });
    });
    assert_eq!(logout, Some(id));
    Ok(())
}

#[test]
fn short_windows_scroll_the_sections_below_the_search_field() -> Result<(), &'static str> {
    let mut rt = Runtime::new(
        live(Settings::default()),
        |model, _| view(model),
        (1000., 440.),
        Env::new(true, 2.),
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    let search = rt.find("settings-search").ok_or("missing search")?;
    let (x, y) = rt.find("General").ok_or("first section missing")?;
    let inside =
        |point: Option<(f32, f32)>| point.is_some_and(|(_, y)| y > search.1 + 16. && y < 440.);
    assert!(!inside(rt.find("Beta")));
    for _ in 0..6 {
        rt.wheel(x, y, -100.);
        rt.frame(1. / 60.);
    }
    for _ in 0..50 {
        rt.frame(1. / 60.);
    }
    assert!(inside(rt.find("Beta")), "{:?}", rt.presented("Beta"));
    assert_eq!(rt.find("settings-search"), Some(search));
    Ok(())
}

#[test]
fn a_font_is_picked_from_the_bundled_and_installed_families() -> Result<(), &'static str> {
    let mut model = live(Settings::default());
    model.selected = TERMINAL;
    model.fonts = fonts::Picker::loaded(vec![
        fonts::Installed {
            name: "Menlo".into(),
            is_mono: true,
        },
        fonts::Installed {
            name: "Georgia".into(),
            is_mono: false,
        },
    ]);
    let mut state = crate::State::default();
    state.home.settings = crate::ui::Load::Ready(model);
    let mut rt = rune::Runtime::new(
        state,
        |s, _| match &s.home.settings {
            crate::ui::Load::Ready(model) => view(model),
            _ => el(),
        },
        (1200., 900.),
        rune::Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.frame(0.);
    crate::test_support::press(&mut rt, "pref-terminal-font");
    assert!(rt.find("font-Menlo").is_some());
    assert!(rt.find("font-Georgia").is_none());
    crate::test_support::press(&mut rt, "font-OpenMono");
    assert!(rt.find("font-picker").is_none());
    let crate::ui::Load::Ready(model) = &rt.state.home.settings else {
        return Err("settings were dropped");
    };
    assert_eq!(
        model.settings.terminal_font.family.as_deref(),
        Some(fonts::OPEN_MONO)
    );
    assert!(rt
        .add_static_font(include_bytes!(
            "../../../../../assets/fonts/OpenMono-Regular.ttf"
        ))
        .iter()
        .any(|family| family == fonts::OPEN_MONO));
    Ok(())
}

#[test]
fn the_icons_are_picked_from_every_library() -> Result<(), &'static str> {
    let mut model = live(Settings::default());
    model.selected = APPEARANCE;
    let mut state = crate::State::default();
    state.home.settings = crate::ui::Load::Ready(model);
    let mut rt = rune::Runtime::new(
        state,
        |s, _| match &s.home.settings {
            crate::ui::Load::Ready(model) => view(model),
            _ => el(),
        },
        (1200., 1400.),
        rune::Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.frame(0.);
    for set in IconSet::ALL.into_iter().rev() {
        crate::test_support::press(&mut rt, "pref-icon-set");
        for offered in IconSet::ALL {
            assert!(rt.find(&format!("icon-set-{}", offered.label())).is_some());
        }
        crate::test_support::press(&mut rt, &format!("icon-set-{}", set.label()));
        assert!(rt.find("icon-set-picker").is_none());
        let crate::ui::Load::Ready(model) = &rt.state.home.settings else {
            return Err("settings were dropped");
        };
        assert_eq!(model.settings.icon_set, set);
    }
    Ok(())
}

#[test]
fn an_open_font_picker_covers_the_rows_below_it() -> Result<(), &'static str> {
    rune::ensure_el_hooks();
    let mut model = live(Settings::default());
    model.selected = APPEARANCE;
    model.fonts = fonts::Picker::loaded(vec![fonts::Installed {
        name: "Georgia".into(),
        is_mono: false,
    }]);
    let mut state = crate::State::default();
    state.home.settings = crate::ui::Load::Ready(model);
    let mut rt = rune::Runtime::new(
        state,
        |s, _| match &s.home.settings {
            crate::ui::Load::Ready(model) => view(model),
            _ => el(),
        },
        (1200., 900.),
        rune::Env::new(true, 1.),
    );
    rt.frame(0.);
    let (x, y) = rt.find("pref-code-font").ok_or("missing code font")?;
    crate::test_support::press(&mut rt, "pref-ui-font");
    let top = rt.element_at(x, y).ok_or("nothing drawn")?;
    assert!(top.path.contains("font-picker"), "{}", top.path);
    Ok(())
}

#[test]
fn the_answer_fills_in_a_status_whose_event_was_missed_but_never_replaces_a_newer_one(
) -> Result<(), Box<dyn std::error::Error>> {
    use krad_protocol::AcpAuthListing;

    let mut model = live(Settings::default());
    let missed: krad_domain::AcpAgentId = "claude-code-acp".parse()?;
    let heard: krad_domain::AcpAgentId = "codex-acp".parse()?;
    let newer = AcpAuthListing::Read {
        status: None,
        can_logout: true,
    };
    model.apply(auth_shown(heard, newer.clone()));
    for agent in [missed, heard] {
        model.apply(Update::AcpAuthAnswered(
            HarnessSpot::default(),
            agent,
            Some(AcpAuthListing::NotInstalled),
        ));
    }
    assert_eq!(
        model.accounts.listed.get(&missed),
        Some(&AcpAuthListing::NotInstalled)
    );
    assert_eq!(model.accounts.listed.get(&heard), Some(&newer));
    Ok(())
}

#[test]
fn categories_head_their_sections_and_searching_keeps_only_the_matching_ones() {
    let mut rt = render_section(live(Settings::default()));
    let top = |rt: &rune::Runtime<_>, key: &str| rt.presented(key).map(|(b, _)| b[1]);
    for (category, first) in [
        ("App", "General"),
        ("Agents", "Harnesses"),
        ("Development", "Languages"),
        ("Integrations", "Code hosts"),
        ("System", "Notifications"),
    ] {
        let heading = top(&rt, &format!("settings-category-{category}"));
        assert!(heading.is_some() && heading < top(&rt, first), "{category}");
    }
    rt.update(|m, _| m.selected = NOTIFICATIONS);
    rt.set_system_reduced_motion(true);
    rt.settle_all();
    rt.frame(1.);
    assert_eq!(top(&rt, "settings-highlight"), top(&rt, "Notifications"));
    rt.update(|m, _| m.query = TextEdit::new("Webhooks"));
    rt.frame(2.);
    assert!(rt.find("settings-category-Integrations").is_some());
    assert!(rt.find("settings-category-Agents").is_none());
}

#[test]
fn a_remote_workspace_shows_and_checks_the_harnesses_of_its_own_host(
) -> Result<(), krad_domain::WslDistroError> {
    let host = Host::Wsl {
        distro: "Ubuntu".parse()?,
    };
    let name = EnvironmentName::new("linux".into());
    let mut model = Model::sample(Settings::default());
    let found = HarnessCheck::Done(HarnessHealth::Found {
        version: Some(HarnessVersion::new(0, 178, 0)),
        sign_in: SignIn::SignedIn,
    });
    model.apply(checked(AgentPreset::Codex, found));
    assert_eq!(cli_status(&model, AgentPreset::Codex).state, "Ready");

    model.look_at(Some((name.clone(), host.clone())));
    assert_eq!(cli_status(&model, AgentPreset::Codex).state, "Unchecked");
    model.request_health_check();
    assert_eq!(
        model.take_action(),
        Some(Action::CheckHealth(HarnessSpot::at(name, None)))
    );
    model.apply(Update::Health(HarnessChecked {
        place: HealthPlace::Ssh { host },
        harness: AgentPreset::Codex,
        check: HarnessCheck::Done(HarnessHealth::Missing),
    }));
    assert_eq!(cli_status(&model, AgentPreset::Codex).state, "Unreachable");

    model.look_at(None);
    assert_eq!(cli_status(&model, AgentPreset::Codex).state, "Ready");
    Ok(())
}

#[test]
fn beta_offers_the_new_home_and_the_model_picker_and_both_change_the_settings() {
    use crate::features::settings::summaries::sections;
    use krad_domain::{HomeDesign, ModelPickerLayout};
    let mut settings = Settings::default();
    let beta = sections(&settings)
        .into_iter()
        .find(|section| section.name == "Beta")
        .map_or_else(Vec::new, |section| section.rows);
    let names: Vec<_> = beta.iter().map(|row| row.title).collect();
    assert_eq!(names, ["Home", "Model picker"]);
    for row in beta {
        if let super::summaries::Control::Cycle { action } = row.control {
            action(&mut settings);
        }
    }
    assert_eq!(settings.beta.home, HomeDesign::Immersive);
    assert_eq!(settings.beta.model_picker, ModelPickerLayout::Stacked);
}
