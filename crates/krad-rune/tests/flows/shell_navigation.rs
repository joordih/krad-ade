use super::*;
use crate::{
    features::session::header::tests::session,
    runtime::profile::{Environment, Group, Profile, Session},
    ui::Load,
};

fn home() -> Model {
    let workspace = |name: &str| Environment {
        id: name.into(),
        groups: vec![Group {
            sessions: (1..=2)
                .map(|id| Session {
                    id: Some(SessionId(id)),
                    ..session()
                })
                .collect(),
            ..Group::default()
        }],
        ..Environment::default()
    };
    Model {
        profile: Load::Ready(Profile {
            environments: vec![workspace("first"), workspace("second")],
            ..Profile::default()
        }),
        ..Model::default()
    }
}

#[test]
fn settings_returns_to_the_invoking_view_and_chat() {
    for page in [Page::Session, Page::Editor] {
        let mut m = home();
        m.open_session(1);
        m.detail.select_pane(2);
        m.detail.hidden.insert(TerminalId(1));
        if page == Page::Editor {
            m.navigate(page);
        }
        m.navigate(Page::Settings);
        assert!(m.chat_key().is_none());
        m.navigate(Page::Settings);
        m.back_to_sessions();
        assert_eq!(m.page, page);
        assert_eq!(m.selected(), Some(1));
        assert_eq!(m.detail.active(&session()), Some(2));
        assert!(m.detail.hidden.contains(&TerminalId(1)));
    }
}

#[test]
fn tabs_are_scoped_to_workspace_and_session_and_follow_ids() {
    let mut m = home();
    m.open_session(1);
    m.detail.select_pane(2);
    m.detail.hidden.insert(TerminalId(1));
    m.open_session(0);
    assert_eq!(m.detail.active(&session()), Some(1));
    assert!(m.detail.hidden.is_empty());
    m.select_environment(1);
    m.open_session(1);
    assert_eq!(m.detail.active(&session()), Some(1));
    assert!(m.detail.hidden.is_empty());
    m.select_environment(0);
    if let Load::Ready(profile) = &mut m.profile {
        profile.environments[0].groups[0].sessions[1]
            .panes
            .swap(1, 2);
    }
    m.open_session(1);
    let restored = m.group().and_then(|g| g.sessions.get(1));
    assert_eq!(restored.and_then(|s| m.detail.active(s)), Some(1));
    assert!(m.detail.hidden.contains(&TerminalId(1)));
}

#[test]
fn settings_returns_to_home_without_opening_a_chat() {
    let mut m = home();
    m.navigate(Page::NewChat);
    m.start_chat.draft.replace_text("unsent");
    m.navigate(Page::Settings);
    m.back_to_sessions();
    assert_eq!(m.page, Page::NewChat);
    assert_eq!(m.start_chat.draft.text, "unsent");
    assert_eq!(m.selected(), None);
}

#[test]
fn returning_from_settings_tracks_the_session_after_reordering() {
    let mut m = home();
    m.open_session(1);
    m.detail.select_pane(2);
    m.navigate(Page::Settings);
    if let Load::Ready(profile) = &mut m.profile {
        profile.environments[0].groups[0].sessions.swap(0, 1);
    }
    m.back_to_sessions();
    assert_eq!(m.selected(), Some(0));
    assert_eq!(m.detail.active(&session()), Some(2));
}

#[test]
fn settings_back_restores_the_original_chat_without_a_forward_step() {
    let mut state = State {
        home: home(),
        ..State::default()
    };
    state.home.open_session(1);
    state.home.detail.select_pane(2);
    state.home.navigate(Page::Settings);
    let mut tx = Tx::default();
    assert!(!go(&mut state, NavigationStep::Forward, &mut tx));
    assert!(go(&mut state, NavigationStep::Back, &mut tx));
    assert_eq!(state.home.page, Page::Session);
    assert_eq!(state.home.selected(), Some(1));
    assert_eq!(state.home.detail.active(&session()), Some(2));
}

fn editor_home(root: &std::path::Path) -> Model {
    let mut m = home();
    if let Load::Ready(profile) = &mut m.profile {
        for env in &mut profile.environments {
            env.local = true;
            root.clone_into(&mut env.groups[0].root);
            env.groups.push(Group {
                root: root.join("other"),
                ..Group::default()
            });
        }
    }
    m.navigate(Page::Editor);
    m
}

#[test]
fn editor_history_and_tabs_are_scoped_to_workspace_even_for_a_shared_root() {
    let root = std::env::temp_dir().join("rune-navigation-shared");
    let mut m = editor_home(&root);
    let mut tx = Tx::default();
    for file in ["first.rs", "second.rs"] {
        m.editor.open_project_file(&root, file.into(), &m.drafts);
        m.editor.track_location(&root, None, &mut m.drafts, &mut tx);
    }
    assert!(m.editor.can_navigate(NavigationStep::Back));
    m.select_environment(1);
    m.sync_editor();
    assert!(m.editor.selected_path().is_none());
    m.editor
        .open_project_file(&root, "separate.rs".into(), &m.drafts);
    m.select_environment(0);
    m.sync_editor();
    m.editor.poll(&root, &mut tx);
    assert_eq!(
        m.editor.selected_path(),
        Some(std::path::Path::new("second.rs"))
    );
    assert!(m.editor.can_navigate(NavigationStep::Back));
    assert!(m.editor.show_tab_at(0));
    assert_eq!(
        m.editor.selected_path(),
        Some(std::path::Path::new("first.rs"))
    );
    assert!(!m.editor.show_tab_at(2));
    m.select_environment(1);
    m.sync_editor();
    assert_eq!(
        m.editor.selected_path(),
        Some(std::path::Path::new("separate.rs"))
    );
}

#[test]
fn returning_to_a_project_waits_for_editor_and_respects_an_explicit_file() {
    let root = std::env::temp_dir().join("rune-navigation-project");
    let mut m = editor_home(&root);
    m.editor
        .open_project_file(&root, "saved.rs".into(), &m.drafts);
    m.navigate(Page::Session);
    m.select_group(1);
    m.select_group(0);
    m.sync_editor();
    assert!(m.editor.project_root().as_os_str().is_empty());
    m.navigate(Page::Editor);
    m.editor
        .open_project_line(&root, "chosen.rs".into(), Some(8), &m.drafts);
    m.editor.poll(&root, &mut Tx::default());
    assert_eq!(
        m.editor.selected_path(),
        Some(std::path::Path::new("chosen.rs"))
    );
    assert!(m.editor.show_tab_at(0));
    assert_eq!(
        m.editor.selected_path(),
        Some(std::path::Path::new("saved.rs"))
    );
    assert!(m.editor.close_selected(true));
    m.select_group(1);
    m.select_group(0);
    m.sync_editor();
    assert!(m.editor.selected_path().is_none());
}

#[test]
fn companion_views_return_to_the_same_chat_after_reordering() {
    use crate::WINDOW;
    use rune::{Env, Runtime};
    let mut state = State {
        home: home(),
        ..State::default()
    };
    if let Load::Ready(p) = &mut state.home.profile {
        p.environments[0].local = true;
    }
    state.home.open_session(1);
    state.home.detail.select_pane(2);
    state.home.detail.hidden.insert(TerminalId(1));
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.frame(0.);
    let poll = |s: &mut State, tx: &mut rune::Tx| {
        s.home.poll(tx);
    };
    rt.update(poll);
    assert!(rt.state.home.chat_key().is_some());
    rt.update(|s, tx| s.home.chat.add_to_draft("Unsent", tx));
    for page in [Page::Kraddie, Page::Automations, Page::Automations] {
        rt.update(|s, tx| s.home.choose_view(page, tx));
        rt.update(poll);
        if rt.state.home.page == Page::Kraddie {
            assert!(rt.state.home.chat_key().is_none());
            assert_eq!(rt.state.home.chat.draft_text(), "");
            if let Load::Ready(p) = &mut rt.state.home.profile {
                p.environments[0].groups[0].sessions.swap(0, 1);
            }
        }
    }
    let m = &rt.state.home;
    assert_eq!(m.page, Page::Session);
    assert_eq!(m.selected(), Some(0));
    assert_eq!(m.detail.active(&session()), Some(2));
    assert!(m.detail.hidden.contains(&TerminalId(1)));
    assert_eq!(m.chat.draft_text(), "Unsent");
}

#[test]
fn unavailable_companion_commands_leave_the_home_draft_alone() {
    use crate::{shell::commands, WINDOW};
    use rune::{Env, Key, KeyEvent, Mods, Runtime};
    let mut state = State {
        home: home(),
        ..State::default()
    };
    state.home.navigate(Page::NewChat);
    state.home.start_chat.draft.replace_text("Not yet sent");
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    rt.frame(0.);
    for name in ["Toggle Kraddies view", "Toggle automations view"] {
        rt.update(commands::open_palette);
        rt.frame(0.);
        for key in [Key::Text(name.into()), Key::Enter] {
            rt.key(KeyEvent {
                key,
                mods: Mods::NONE,
            });
            rt.frame(0.);
        }
        assert_eq!(rt.state.home.page, Page::NewChat);
        assert_eq!(rt.state.home.start_chat.draft.text, "Not yet sent");
        assert!(rt.state.home.chat_key().is_none());
    }
}

#[test]
fn editor_layout_survives_switching_projects_without_open_files() {
    use crate::test_support::press;
    use rune::{Env, Runtime};

    let root = std::env::temp_dir().join("rune-editor-layout");
    let mut state = State {
        home: editor_home(&root),
        ..State::default()
    };
    state.home.editor.poll(&root, &mut Tx::default());
    let mut rt = Runtime::new(state, crate::view, (1440., 900.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.set_strict_keys(true);
    rt.frame(0.);
    let width = |rt: &Runtime<State>| {
        rt.presented("project-files")
            .map_or(f32::NAN, |(bounds, _)| bounds[2])
    };
    let initial = width(&rt);
    let (x, y) = rt.find("Resize project files").unwrap_or_default();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.);
    rt.pointer_move(x + 60., y);
    rt.frame(0.);
    rt.pointer_up(x + 60., y);
    rt.frame(0.);
    let enlarged = width(&rt);
    assert!((enlarged - initial - 60.).abs() < 1.);
    press(&mut rt, "editor-util-activity");
    for index in [1, 0] {
        rt.update(move |s, tx| {
            s.home.select_group(index);
            s.home.sync_editor();
            if let Some(project) = s.home.editor_project() {
                s.home.editor.poll(&project.root, tx);
            }
        });
        rt.frame(0.);
        let expected = if index == 0 { enlarged } else { initial };
        assert!(
            (width(&rt) - expected).abs() < 1.,
            "project {index}: {} vs {expected}",
            width(&rt)
        );
        assert_eq!(rt.find("editor-util-body-activity").is_some(), index == 0);
        assert!(rt.state.home.editor.selected_path().is_none());
    }
}
