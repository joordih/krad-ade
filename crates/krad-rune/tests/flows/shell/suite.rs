use std::time::Duration;
mod extensions;
mod projects;
mod sessions;
use super::*;
use crate::{test_support::press, view as app_view, State, WINDOW};
use rune::{Env, Runtime, TextEdit};

fn wait_for(rt: &mut Runtime<State>, name: &str) {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while rt.find(name).is_none() {
        assert!(std::time::Instant::now() < deadline, "Missing {name}");
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.01);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn changing_workspaces_discards_old_notes_and_uses_the_active_project() {
    let mut model = Model {
        page: Page::Notes,
        profile: Load::Ready(Profile {
            environments: vec![
                Environment::default(),
                Environment {
                    selected_group: 1,
                    groups: vec![Group::default(), Group::default()],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        notes: Load::Ready(live_notes::Model::default()),
        ..Default::default()
    };
    model.select_environment(1);
    assert!(model.notes_mut().is_none());
    assert_eq!(model.group, 1);
    assert_eq!(model.page, Page::Notes);
}

#[test]
fn home_switches_workspaces_and_sections_without_opening_previews() {
    let mut state = State::default();
    assert!(!state.preview);
    assert_eq!(state.home.page, Page::Session);
    state.home.profile = Load::Ready(Profile {
        environments: ["First", "Second"]
            .into_iter()
            .map(|name| Environment {
                name: name.into(),
                groups: vec![Group {
                    name: name.into(),
                    sessions: vec![profile::Session {
                        title: name.into(),
                        waiting: name == "Second",
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    });
    let mut rt = Runtime::new(
        state,
        app_view,
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    assert!(rt.find("home-session-detail").is_some());
    press(&mut rt, "rail-session-0-0");
    assert_eq!(rt.state.home.session, Some(0));
    press(&mut rt, "Workspaces");
    press(&mut rt, "workspace-1");
    assert_eq!(
        rt.state.home.group().map(|g| g.name.as_str()),
        Some("Second")
    );
    assert_eq!(rt.state.home.session, None);
    assert_eq!(rt.state.home.selected(), Some(0));
    for (name, page) in [
        ("Notes", Page::Notes),
        ("Review", Page::Review),
        ("Variants", Page::Variants),
        ("Sessions", Page::Session),
    ] {
        press(&mut rt, "Change view");
        rt.settle_all();
        rt.frame(0.);
        press(&mut rt, &format!("view-{name}"));
        assert_eq!(rt.state.home.page, page);
        assert!(!rt.state.preview);
    }
    press(&mut rt, "Attention");
    press(&mut rt, "waiting-0-0");
    assert_eq!(rt.state.home.session, Some(0));
    press(&mut rt, "Search");
    assert!(rt.find(crate::features::palette::QUERY_KEY).is_some());
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: rune::Mods::default(),
    });
    rt.frame(1. / 60.);
    assert!(rt.find(crate::features::palette::QUERY_KEY).is_none());
}

#[test]
fn narrow_home_can_switch_projects_and_search_across_them() {
    let mut state = State::default();
    state.home.profile = Load::Ready(Profile {
        environments: vec![Environment {
            local: true,
            groups: ["Docs", "Client"]
                .into_iter()
                .map(|name| Group {
                    name: name.into(),
                    root: std::path::PathBuf::from("/").join(name),
                    sessions: vec![profile::Session {
                        title: name.into(),
                        ..Default::default()
                    }],
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }],
        ..Default::default()
    });
    let mut rt = Runtime::new(
        state,
        app_view,
        (540., 560.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    let mut chrome = rune::ChromeInsets::default();
    chrome.leading = 78.;
    rt.set_chrome_insets(chrome);
    rt.set_strict_keys(true);
    rt.frame(0.);
    assert!(rt.find("session-rail").is_none());
    assert!(rt.find("home-session-detail").is_some());
    press(&mut rt, "All sessions");
    let anchor = rt.presented("All sessions").map_or(-1., |(b, _)| b[0]);
    assert!(rt
        .presented("session-switcher")
        .is_some_and(|(b, _)| (b[0] - anchor).abs() < 1.));
    assert!(rt
        .presented("session-switcher")
        .is_some_and(|(b, _)| b[0] + b[2] <= 540.));
    assert!(rt.find("home-session-detail").is_some());
    assert!(rt.find("home-session-overview").is_none());
    press(&mut rt, "All sessions");
    assert!(rt.find("session-switcher").is_none());
    press(&mut rt, "All sessions");
    press(&mut rt, "switch-session-1");
    assert_eq!(rt.state.home.group, 1);
    assert!(rt.find("session-switcher").is_none());
    press(&mut rt, "Toggle sidebar");
    press(&mut rt, "rail-session-1-0");
    assert_eq!(rt.state.home.group, 1);
    assert!(rt.find("project-drawer").is_none());
    assert_eq!(rt.state.home.selected(), Some(0));
    assert!(rt.find("session-0-0").is_none());
    press(&mut rt, "Search");
    assert!(rt.find(crate::features::palette::QUERY_KEY).is_some());
    rt.update(|s, _| s.palette.query = TextEdit::new("DOC"));
    rt.frame(1. / 60.);
    press(&mut rt, "palette-item-0");
    assert!(!rt.state.palette.open);
    assert_eq!(rt.state.home.group, 0);
    assert_eq!(rt.state.home.session, Some(0));
}

fn sessions_profile() -> Profile {
    Profile {
        environments: vec![Environment {
            name: "Workspace".into(),
            groups: vec![
                Group {
                    name: "Empty".into(),
                    ..Group::default()
                },
                Group {
                    name: "Krad".into(),
                    sessions: ["Split runtime", "Fix reconnect"]
                        .into_iter()
                        .map(|title| profile::Session {
                            title: title.into(),
                            waiting: title == "Fix reconnect",
                            ..Default::default()
                        })
                        .collect(),
                    ..Group::default()
                },
            ],
            ..Environment::default()
        }],
        ..Profile::default()
    }
}

fn sessions_scene(width: f32) -> Runtime<State> {
    let mut state = State::default();
    state.home.profile = Load::Ready(sessions_profile());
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

#[test]
fn sessions_entry_docks_projects_and_sessions_and_selects_the_waiting_detail() {
    let mut rt = sessions_scene(WINDOW.0);
    let rail = rt.presented("session-rail").map(|(r, _)| r);
    assert!(
        rail.is_some_and(|[x, _, w, _]| (x - 8.).abs() < 0.1 && (w - 240.).abs() < 0.1),
        "rail at {rail:?}"
    );
    for key in [
        "Home",
        "Search sessions",
        "project-0",
        "project-0-empty",
        "project-1",
        "rail-session-1-0",
        "rail-session-1-1",
    ] {
        assert!(rt.find(key).is_some(), "Missing {key}");
    }
    assert!(rt.find("sessions-empty").is_some());
    press(&mut rt, "rail-session-1-0");
    assert_eq!(
        (rt.state.home.group, rt.state.home.selected()),
        (1, Some(0))
    );
    assert!(rt.find("home-session-detail").is_some());
    let chat = rt.presented("session-chat").map(|(r, _)| r[0]);
    assert!(
        chat.is_some_and(|x| (x - 248.).abs() < 0.1),
        "chat at {chat:?}"
    );
    assert!(rt.find("project-0").is_some());
    assert!(rt.find("project-1").is_some());
    press(&mut rt, "Home");
    press(&mut rt, "project-0");
    assert_eq!(rt.state.home.selected(), None);
    assert!(rt.find("sessions-empty").is_some());
    let mut tx = Tx::default();
    rt.state.home.select_group(1);
    rt.state.home.poll(&mut tx);
    assert_eq!(rt.state.home.session, Some(1));
}

#[test]
fn home_opens_composer_and_escape_keeps_the_chat_in_place() {
    let mut rt = sessions_scene(WINDOW.0);
    press(&mut rt, "project-1");
    assert!(rt.find("home-session-detail").is_some());
    press(&mut rt, "Home");
    assert!(rt.find("new-chat-draft").is_some());
    press(&mut rt, "rail-session-1-1");
    assert_eq!(rt.state.home.selected(), Some(1));
    rt.update(|s, tx| {
        assert!(!s.home.key(
            &KeyEvent {
                key: Key::Escape,
                mods: rune::Mods::default(),
            },
            tx,
        ));
    });
    rt.frame(1. / 60.);
    assert_eq!(rt.state.home.selected(), Some(1));
    assert!(rt.find("home-session-detail").is_some());
}

#[test]
fn empty_workspace_keeps_its_real_empty_state() {
    let mut state = State::default();
    state.home.profile = Load::Ready(Profile {
        environments: vec![Environment::default()],
        ..Profile::default()
    });
    let mut rt = Runtime::new(
        state,
        app_view,
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    assert!(rt.find("session-rail").is_none());
    assert!(rt.find("Workspaces").is_some());
}

#[test]
fn variant_projects_survive_switching_away_and_back_without_a_second_snapshot(
) -> std::io::Result<()> {
    use krad_domain::{EnvironmentData, EnvironmentName};
    let mut env = EnvironmentData::empty(EnvironmentName::new("local".into()));
    let group = env.add_group(std::env::temp_dir(), None);
    let chip = format!("variant-group-{}", group.0);
    let mut state = State::default();
    state.home.bridge = crate::runtime::bridge::Bridge::for_project(env)?;
    state.home.profile = Load::Ready(Profile {
        environments: ["local", "other"]
            .map(|id| Environment {
                id: id.into(),
                name: id.into(),
                local: true,
                ..Environment::default()
            })
            .into(),
        ..Profile::default()
    });
    state.home.navigate(Page::Variants);
    let mut rt = Runtime::new(
        state,
        app_view,
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    wait_for(&mut rt, &chip);
    press(&mut rt, "Workspaces");
    press(&mut rt, "workspace-1");
    assert!(rt.find(&chip).is_none());
    press(&mut rt, "Workspaces");
    press(&mut rt, "workspace-0");
    assert!(rt.find(&chip).is_some());
    Ok(())
}

#[test]
fn escape_closes_the_new_chat_picker_before_leaving_the_draft() {
    let mut state = State::default();
    state.home.page = Page::NewChat;
    state.home.start_chat.draft.replace_text("Keep this draft");
    let mut rt = Runtime::new(
        state,
        |state, _| crate::features::chat::start::view(&state.home.start_chat, "Test", false, None),
        WINDOW,
        Env {
            scale: 1.,
            system_dark: true,
        },
    );
    let escape = |rt: &mut Runtime<State>| {
        rt.update(|s, tx| {
            assert!(commands::key(
                s,
                &KeyEvent {
                    key: Key::Escape,
                    mods: rune::Mods::default()
                },
                tx
            ));
        });
        rt.frame(0.);
    };
    rt.frame(0.);
    press(&mut rt, "Choose harness");
    assert!(rt.find("start-chat-picker").is_some());
    escape(&mut rt);
    assert_eq!(rt.state.home.page, Page::NewChat);
    assert!(rt.find("start-chat-picker").is_none());
    assert!(!rt.state.home.creation.pending());
    escape(&mut rt);
    assert_eq!(rt.state.home.page, Page::Session);
    assert_eq!(rt.state.home.start_chat.draft.text, "Keep this draft");
}

#[test]
fn workspace_folder_actions_reach_the_runtime() -> Result<(), Box<dyn std::error::Error>> {
    use krad_domain::{EnvironmentData, EnvironmentName};
    let env = EnvironmentData::empty(EnvironmentName::new("workspace".into()));
    let mut state = State::default();
    state.home.bridge = crate::runtime::bridge::Bridge::for_project(env.clone())?;
    state.home.profile = Load::Ready(Profile {
        environments: vec![env.into()],
        ..Profile::default()
    });
    let mut rt = Runtime::new(
        state,
        app_view,
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    wait_for(&mut rt, "Add project");
    let folder = std::env::temp_dir().canonicalize()?;
    let open = |rt: &mut Runtime<State>, action: &str, path: &str| {
        press(rt, action);
        assert!(rt.find("workspace-folder-path").is_some());
        rt.key(KeyEvent {
            key: Key::Text(path.into()),
            mods: rune::Mods::default(),
        });
        rt.frame(0.01);
        press(rt, "Open folder");
    };
    open(&mut rt, "Add project", "relative");
    wait_for(&mut rt, "folder-error");
    press(&mut rt, "Cancel");
    press(&mut rt, "Add project");
    press(&mut rt, "Browse…");
    assert_eq!(
        rt.file_dialog().map(|(kind, _)| kind),
        Some(rune::FileDialogKind::Folder)
    );
    assert!(!rt.file_dialog_multiple());
    rt.resolve_file_dialog(Some(folder.clone()))?;
    rt.frame(0.01);
    assert!(!rt.state.home.folder.pending());
    assert!(rt.state.home.group().is_none());
    press(&mut rt, "Browse…");
    rt.resolve_file_dialog(None)?;
    rt.frame(0.01);
    press(&mut rt, "Open folder");
    wait_for(&mut rt, "New chat");
    assert_eq!(rt.state.home.group().ok_or("no project")?.root, folder);
    press(&mut rt, "Workspaces");
    open(&mut rt, "Add project", &folder.to_string_lossy());
    wait_for(&mut rt, "folder-error");
    press(&mut rt, "Cancel");
    press(&mut rt, "sidebar-new-workspace");
    assert!(rt.find("workspace-folder-path").is_some());
    press(&mut rt, "Cancel");
    press(&mut rt, "Workspaces");
    let (_, create) = rt.find("New workspace").ok_or("missing workspace action")?;
    let (_, active) = rt.find("workspace-0").ok_or("missing active workspace")?;
    let (_, add) = rt.find("Add project").ok_or("missing project action")?;
    assert!(create < active && active < add);
    open(&mut rt, "New workspace", &folder.to_string_lossy());
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while rt.state.home.folder.pending() {
        assert!(std::time::Instant::now() < deadline);
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.01);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_ne!(
        rt.state.home.environment().ok_or("no workspace")?.id,
        "workspace"
    );
    assert_eq!(rt.state.home.group().ok_or("no project")?.root, folder);
    Ok(())
}

fn settings_screen() -> Result<Runtime<State>, Box<dyn std::error::Error>> {
    use krad_domain::{EnvironmentData, EnvironmentName, Settings};
    let mut state = State::default();
    let env = EnvironmentData::empty(EnvironmentName::new("workspace".into()));
    state.home.bridge = crate::runtime::bridge::Bridge::for_project(env.clone())?;
    state.home.profile = Load::Ready(Profile {
        environments: vec![env.into()],
        ..Profile::default()
    });
    state.home.settings = Load::Ready(live_settings::Model::from_settings(Settings::default()));
    state.home.page = Page::Settings;
    let mut rt = Runtime::new(state, app_view, WINDOW, Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    let ready = std::time::Instant::now() + Duration::from_secs(10);
    while rt.find("settings-status").is_some() {
        assert!(std::time::Instant::now() < ready, "settings unavailable");
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.01);
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(rt)
}

#[test]
fn clicking_outside_the_default_model_list_closes_it_without_applying(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut rt = settings_screen()?;
    press(&mut rt, "Harnesses");
    wait_for(&mut rt, "pref-default-model");
    press(&mut rt, "pref-default-model");
    assert!(rt.find("default-options").is_some());
    rt.pointer_down(10., 10.);
    rt.pointer_up(10., 10.);
    rt.frame(0.);
    assert!(rt.find("default-options").is_none());
    assert!(rt.find("settings-apply").is_none());
    Ok(())
}

#[test]
fn appearance_browser_keeps_changes_in_the_draft_until_apply(
) -> Result<(), Box<dyn std::error::Error>> {
    use krad_domain::{Settings, WindowMaterial};
    let mut rt = settings_screen()?;
    press(&mut rt, "Appearance");
    wait_for(&mut rt, "theme-krad-dusk");
    press(&mut rt, "Next themes");
    assert!(rt.find("theme-krad-dusk").is_none());
    assert!(rt.find("theme-xcode-light").is_some());
    press(&mut rt, "Previous themes");
    press(&mut rt, "theme-krad-dusk");
    let model = rt.state.home.settings_mut().ok_or("missing settings")?;
    assert_eq!(model.settings.theme_selection(None).dark.0, "krad-dusk");
    assert_eq!(model.applied(), &Settings::default());
    press(&mut rt, "settings-discard");
    assert!(rt.find("settings-apply").is_none());
    press(&mut rt, "theme-krad-forest");
    press(&mut rt, "pref-material");
    press(&mut rt, "settings-apply");
    let saved = std::time::Instant::now() + Duration::from_secs(10);
    while rt.find("settings-apply").is_some() {
        assert!(std::time::Instant::now() < saved, "theme was not applied");
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.01);
        std::thread::sleep(Duration::from_millis(5));
    }
    let settings = rt
        .state
        .home
        .settings_mut()
        .ok_or("missing settings")?
        .applied();
    assert_eq!(settings.theme_selection(None).dark.0, "krad-forest");
    assert_ne!(settings.window_material, WindowMaterial::Glass);
    Ok(())
}

#[test]
fn companions_are_absent_from_views_and_palette_even_when_connected(
) -> Result<(), Box<dyn std::error::Error>> {
    use krad_domain::{EnvironmentData, EnvironmentName};
    let mut state = State::default();
    let env = EnvironmentData::empty(EnvironmentName::new("workspace".into()));
    state.home.profile = Load::Ready(Profile {
        environments: vec![env.clone().into()],
        ..Profile::default()
    });
    assert!(!state.home.can_hatch());
    state.home.bridge = crate::runtime::bridge::Bridge::for_project(env)?;
    let mut rt = Runtime::new(state, app_view, WINDOW, Env::new(true, 1.));
    rt.frame(0.);
    wait_for(&mut rt, "Add project");
    press(&mut rt, "Change view");
    assert!(rt.find("view-Notes").is_some());
    assert!(rt.find("view-Kraddies").is_none());
    assert!(rt.find("view-Automations").is_none());
    assert!(!rt.state.home.can_hatch());
    rt.update(commands::open_palette);
    for name in ["Hatch a Kraddie", "Kraddies", "Automations"] {
        rt.update(|s, _| {
            s.palette.query.replace_text(name);
            s.palette.reset_selection();
        });
        rt.frame(0.);
        assert!(rt.find("palette-item-0").is_none(), "{name}");
    }
    Ok(())
}

#[test]
fn filtering_settings_keeps_the_search_focus_and_the_draft(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut rt = settings_screen()?;
    press(&mut rt, "Notifications");
    press(&mut rt, "quiet-hours-toggle");
    let draft = rt
        .state
        .home
        .settings_mut()
        .ok_or("missing settings")?
        .settings
        .clone();
    press(&mut rt, "settings-search");
    for (query, target) in [
        ("Harnesses", "pref-default-model"),
        ("zzzz", "settings-empty"),
    ] {
        rt.key(KeyEvent {
            key: Key::Text(query.into()),
            mods: rune::Mods::default(),
        });
        rt.frame(0.01);
        assert!(rt.find(target).is_some(), "{target}");
        assert_eq!(
            crate::test_support::focused(&rt).as_deref(),
            Some("settings-search")
        );
        assert!(rt.find("settings-apply").is_some());
        assert_eq!(
            rt.state
                .home
                .settings_mut()
                .ok_or("missing settings")?
                .settings,
            draft
        );
    }
    Ok(())
}

#[test]
fn general_opens_first_and_choosing_a_harness_only_edits_the_draft(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut rt = settings_screen()?;
    rt.state
        .home
        .settings_mut()
        .ok_or("missing settings")?
        .apply(live_settings::adapter::Update::Agents(
            krad_domain::Host::default(),
            krad_domain::AgentPreset::NATIVE.to_vec(),
        ));
    assert!(rt.find("settings-section-0").is_some());
    let saved = rt
        .state
        .home
        .settings_mut()
        .ok_or("missing settings")?
        .applied()
        .clone();
    press(&mut rt, "pref-default-harness");
    assert!(rt.find("default-options").is_some());
    assert!(rt.find("settings-apply").is_none());
    let (index, harness) = krad_domain::AgentPreset::NATIVE
        .into_iter()
        .enumerate()
        .find(|(_, item)| *item != saved.default_harness)
        .ok_or("no other harness")?;
    press(&mut rt, &format!("default-harness-option-{index}"));
    assert!(rt.find("default-options").is_none());
    let m = rt.state.home.settings_mut().ok_or("missing settings")?;
    assert_eq!(m.settings.default_harness, harness);
    assert_eq!(m.applied(), &saved);
    press(&mut rt, "settings-discard");
    assert_eq!(
        rt.state
            .home
            .settings_mut()
            .ok_or("missing settings")?
            .settings,
        saved
    );
    Ok(())
}

#[test]
fn terminal_preferences_follow_apply_and_discard_in_both_panes(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut rt = settings_screen()?;
    press(&mut rt, "Terminal");
    press(&mut rt, "copy-mode-Both");
    press(&mut rt, "terminal-font-inc");
    press(&mut rt, "settings-discard");
    assert_eq!(
        rt.state.home.detail.terminal.copy_mode,
        krad_domain::CopyMode::Shortcut
    );
    press(&mut rt, "copy-mode-OnSelect");
    press(&mut rt, "terminal-font-inc");
    press(&mut rt, "settings-apply");
    let end = std::time::Instant::now() + Duration::from_secs(8);
    while rt.state.home.detail.terminal.copy_mode != krad_domain::CopyMode::OnSelect {
        assert!(
            std::time::Instant::now() < end,
            "terminal settings not received"
        );
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.01);
        std::thread::sleep(Duration::from_millis(5));
    }
    for pane in [
        &rt.state.home.detail.terminal,
        &rt.state.home.detail.split.terminal,
    ] {
        assert_eq!(pane.copy_mode, krad_domain::CopyMode::OnSelect);
        assert_eq!(pane.font.size.map(krad_domain::FontSize::points), Some(14));
    }
    Ok(())
}
