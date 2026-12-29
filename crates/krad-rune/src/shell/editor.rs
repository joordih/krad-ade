use super::{content::caption, Load, Model};
use crate::runtime::extensions::Dock;
use crate::{
    features::editor::{self as live_editor, LanguageSetup, UtilityTab},
    features::session as live_session,
    runtime::profile::{Environment, Group, Pane, Session},
    ui::MUTED,
    Page,
};
use krad_domain::NodeKind;
use rune::{col, El, Tx};
use std::path::Path;

pub(super) fn chat_pane(detail: &live_session::Model, session: &Session) -> Option<usize> {
    let local = |pane: &Pane| pane.kind == NodeKind::Chat && !pane.cloud;
    detail
        .active(session)
        .filter(|index| session.panes.get(*index).is_some_and(local))
        .or_else(|| {
            session
                .panes
                .iter()
                .position(|pane| local(pane) && Some(pane.id) == session.last_chat)
        })
        .or_else(|| session.panes.iter().position(local))
}

impl Model {
    pub(super) fn kept_session(&self, page: Page) -> Option<usize> {
        match (self.page, page) {
            (Page::Session, Page::NewChat) if self.creation.inline() => self.selected(),
            (Page::Session, Page::Editor) => self.selected(),
            (Page::Editor, Page::Session | Page::Editor) => self.session,
            _ => None,
        }
    }

    pub(crate) fn can_ask_agent(&self) -> bool {
        self.page == Page::Editor
            && self.bridge.connected()
            && !self.bridge.read_only()
            && self.chat_key().is_some()
    }

    pub(crate) fn ask_agent(&mut self, reference: &str, tx: &mut Tx) -> bool {
        if !self.can_ask_agent() {
            return false;
        }
        self.cancel_switch();
        self.chat.add_to_draft(reference, tx);
        true
    }

    fn editor_activity(&self, session: &Session) -> Vec<String> {
        let Some(env) = self.environment() else {
            return Vec::new();
        };
        self.bridge
            .inbox
            .items
            .iter()
            .filter(|notice| {
                notice.target.environment.as_str() == env.id
                    && session
                        .panes
                        .iter()
                        .any(|pane| pane.id == notice.target.terminal)
            })
            .map(|notice| format!("{} · {}", notice.kind.display_name(), notice.title))
            .collect()
    }

    fn session_in_editor(&self) -> Option<&Session> {
        if self.page != Page::Editor {
            return None;
        }
        self.group()?.sessions.get(self.selected()?)
    }

    pub(super) fn local_project(&self) -> Option<(&Environment, &Group)> {
        let Load::Ready(profile) = &self.profile else {
            return None;
        };
        profile
            .environments
            .get(profile.active)
            .filter(|env| env.local)
            .and_then(|env| Some((env, env.groups.get(self.group)?)))
            .filter(|(_, group)| group.root.is_absolute())
    }

    pub(super) fn can_toggle_minimap(&self) -> bool {
        self.page == Page::Editor
            && self.editor_project().is_some()
            && self.bridge.connected()
            && !self.bridge.read_only()
            && self
                .settings_ref()
                .is_some_and(crate::features::settings::Model::can_apply_shortcut)
    }

    pub(super) fn toggle_minimap(&mut self) {
        if self.can_toggle_minimap() {
            if let Some(model) = self.settings_mut() {
                model.toggle_minimap();
            }
        }
    }

    fn language_setup(&self) -> Option<LanguageSetup> {
        let Load::Ready(model) = &self.settings else {
            return None;
        };
        if self.page != Page::Editor || !self.bridge.connected() {
            return None;
        }
        let (project, link) = self.project_files()?;
        let dir = self
            .bridge
            .profile_dir
            .clone()
            .or_else(krad_store::config_dir)?;
        Some(
            LanguageSetup::local(&project.environment, &project.root, &dir, model.applied())
                .on(link),
        )
    }

    pub(crate) fn reload_workspace(&mut self) {
        if let Some((project, _)) = self.remote_files.ready() {
            self.editor.request_reload(&project.root);
            return;
        }
        let Some((env, group)) = self.local_project() else {
            return;
        };
        let root = group.root.clone();
        if let Some(id) = group.id {
            self.bridge.refresh_git(&env.id, id);
        }
        self.editor.request_reload(&root);
        self.detail.invalidate_changes();
    }

    fn sync_git(&mut self) -> bool {
        let Some((env, group)) = self.local_project() else {
            return self.editor.show_git(Path::new(""), None);
        };
        let (id, root) = (env.id.clone(), group.root.clone());
        let read = self.bridge.project_git(&id, &root);
        self.editor.show_git(&root, read)
    }

    pub(super) fn sync_editor(&mut self) -> bool {
        let size = self.settings_ref().map_or_else(
            || self.bridge.code_size(),
            |model| model.applied().editor_font.size,
        );
        let resized = self.editor.font_size != size;
        self.editor.font_size = size;
        if self.page != Page::Editor {
            if self.editor.use_language(None) {
                self.drafts.bind_editor(None);
            }
            self.editor.chat_subtitle = None;
            self.editor.show_git(Path::new(""), None);
            return resized;
        }
        self.restore_files();
        let preferences = match &self.settings {
            Load::Ready(model) => Some((
                model.applied().editor.minimap,
                model.applied().editor.problem_lens,
            )),
            _ => None,
        };
        let subtitle = self
            .session_in_editor()
            .map(|session| super::editor_chat::subtitle(self, session))
            .filter(|title| !title.is_empty());
        let language = self.language_setup();
        let mut changed = self.sync_git() || resized || self.editor.chat_subtitle != subtitle;
        let enabled = language.is_some();
        if self.editor.use_language(language) {
            self.editor.language_waker(self.bridge.waker());
            self.drafts
                .bind_editor(enabled.then(|| self.editor.draft_sink()));
            changed = true;
        }
        self.editor.chat_subtitle = subtitle;
        let ask = live_editor::Ask::offered(self.can_ask_agent());
        changed |= self.editor.ask != ask;
        self.editor.ask = ask;
        let target = self.editor_chat_target();
        changed |= self.editor.chat_target != target;
        self.editor.chat_target = target;
        if let Some((minimap, problem_lens)) = preferences {
            changed |= self.editor.minimap != minimap || self.editor.problem_lens != problem_lens;
            self.editor.minimap = minimap;
            self.editor.problem_lens = problem_lens;
        }
        changed
    }
}

fn extension_drawer(m: &Model) -> Option<live_editor::TerminalBody> {
    m.editor
        .shows_utility(UtilityTab::Extension)
        .then(|| super::extensions::page::docked(m, Dock::Utilities).into())
}

fn drawer_contents(
    m: &Model,
    session: &Session,
) -> (Option<live_editor::TerminalBody>, Vec<String>) {
    let terminal = if m.editor.shows_utility(UtilityTab::Terminal) {
        m.detail
            .shell(session)
            .map(|index| {
                live_session::terminal::editor_view(&m.detail.terminal, Some(&session.panes[index]))
            })
            .or_else(|| {
                m.terminal_offer(session)
                    .map(live_session::terminal::Offer::editor_view)
            })
            .map(|body| live_editor::TerminalBody {
                main: body.key(live_editor::SESSION_TERMINAL_KEY),
                split: m
                    .detail
                    .split
                    .editor
                    .and_then(|_| m.detail.split_index(session))
                    .map(|i| {
                        live_session::terminal::view(
                            &m.detail.split.terminal,
                            Some(&session.panes[i]),
                        )
                    }),
            })
    } else {
        extension_drawer(m)
    };
    let activity = if m.editor.shows_utility(UtilityTab::Activity) {
        m.editor_activity(session)
    } else {
        Vec::new()
    };
    (terminal, activity)
}

pub(super) fn view(m: &Model, reduced: bool, width: f32, height: f32) -> El {
    let Some(session) = m.session_in_editor() else {
        return live_editor::view_full(
            &m.editor,
            &m.drafts,
            super::editor_terminals::empty(m)
                .map(Into::into)
                .or_else(|| extension_drawer(m)),
            super::editor_chat::empty_panel(m),
            &[],
            (width, height),
            None,
        );
    };
    let (terminal, activity) = drawer_contents(m, session);
    let key = m.chat_key();
    let chat = key
        .as_ref()
        .map(|chat| {
            let (status, live) = m.session_conversation(
                Some(chat),
                live_editor::chat_panel_width(&m.editor, width),
                reduced,
            );
            live.unwrap_or_else(|| {
                col()
                    .key("editor-chat-status")
                    .grow(1.)
                    .center()
                    .child(caption(status, MUTED))
            })
        })
        .or_else(|| super::editor_chat::empty_panel(m))
        .map(|chat| match m.editor_chat_problem() {
            Some(message) => col()
                .grow(1.)
                .min_h(0.)
                .child(caption(message, MUTED).wrap().px(10.).role("alert"))
                .child(chat),
            None => chat,
        });
    live_editor::view_full(
        &m.editor,
        &m.drafts,
        terminal,
        chat,
        &activity,
        (width, height),
        super::editor_terminals::actions(m, session),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::profile::{Environment, Group, Profile};
    use krad_domain::{Minimap, ProblemLens, SessionId, TerminalId};
    use std::path::PathBuf;

    fn pane(id: u64, kind: NodeKind) -> Pane {
        Pane {
            text_scale: krad_domain::TextScale::default(),
            id: TerminalId(id),
            cloud: false,
            title: format!("pane {id}"),
            kind,
            file: None,
            transcript: None,
            extension: None,
            lines: std::sync::Arc::default(),
        }
    }

    fn session() -> Session {
        Session {
            id: Some(SessionId(3)),
            title: "Fix the parser".into(),
            last_chat: Some(TerminalId(2)),
            panes: vec![pane(1, NodeKind::Terminal), pane(2, NodeKind::Chat)],
            ..Session::default()
        }
    }

    fn home() -> Model {
        Model {
            profile: Load::Ready(Profile {
                environments: vec![Environment {
                    id: "local".into(),
                    local: true,
                    groups: vec![Group {
                        name: "krad".into(),
                        root: PathBuf::from("/tmp"),
                        sessions: vec![Session::default(), session()],
                        ..Group::default()
                    }],
                    ..Environment::default()
                }],
                ..Profile::default()
            }),
            ..Model::default()
        }
    }

    #[test]
    fn editor_chat_selector_keeps_files_and_independent_drafts() -> std::io::Result<()> {
        use crate::test_support::press;
        use rune::{Env, Runtime};
        let root = std::env::temp_dir().join(krad_domain::new_uuid());
        std::fs::create_dir(&root)?;
        std::fs::write(root.join("main.rs"), "fn main() {}")?;
        let mut m = home();
        if let Load::Ready(profile) = &mut m.profile {
            let group = &mut profile.environments[0].groups[0];
            group.root = root.clone();
            group.sessions[0] = Session {
                id: Some(SessionId(7)),
                title: "Other session".into(),
                panes: vec![pane(3, NodeKind::Chat), pane(4, NodeKind::Chat)],
                ..Session::default()
            };
        }
        m.navigate(Page::Editor);
        m.editor
            .open_project_file(&root, "main.rs".into(), &m.drafts);
        let mut rt = Runtime::new(
            crate::State {
                home: m,
                ..Default::default()
            },
            crate::view,
            crate::WINDOW,
            Env::new(true, 1.),
        );
        rt.set_strict_keys(true);
        rt.frame(0.);
        for (row, terminal, draft, next) in [
            (0, 3, "", "first"),
            (1, 4, "", "second"),
            (2, 2, "", "third"),
            (1, 4, "second", "second"),
            (0, 3, "first", "first"),
            (2, 2, "third", "third"),
        ] {
            press(&mut rt, "editor-chat-header");
            assert!(rt.find("editor-chat-row-3").is_none());
            press(&mut rt, &format!("editor-chat-row-{row}"));
            rt.update(|s, tx| {
                let m = &mut s.home;
                assert_eq!(m.page, Page::Editor);
                let key = m.chat_key();
                assert_eq!(key.as_ref().map(|k| k.terminal), Some(TerminalId(terminal)));
                m.bridge.poll(&mut m.chat, key, false);
                assert_eq!(m.chat.draft_text(), draft);
                m.chat.restore_draft(next.into());
                let session = m.session_in_editor().and_then(|s| s.id);
                m.editor.track_location(&root, session, &mut m.drafts, tx);
                assert_eq!(m.editor.selected_path(), Some(Path::new("main.rs")));
            });
            rt.frame(0.01);
        }
        press(&mut rt, "editor-chat-header");
        assert!(rt.find("editor-chat-group-0").is_some());
        assert!(rt.find("editor-chat-group-1").is_some());
        for key in [rune::Key::Text("pAnE 4".into()), rune::Key::Enter] {
            rt.key(rune::KeyEvent {
                key,
                mods: rune::Mods::NONE,
            });
            rt.frame(0.01);
        }
        assert_eq!(
            rt.state.home.chat_key().map(|k| k.terminal),
            Some(TerminalId(4))
        );
        assert!(rt.find("editor-chat-selector").is_none());
        std::fs::remove_dir_all(&root)
    }

    #[test]
    fn opening_the_editor_keeps_the_session_and_its_live_panes() {
        let mut m = home();
        m.open_session(1);
        m.detail.select_pane(0);
        m.navigate(Page::Editor);
        assert_eq!(m.page, Page::Editor);
        assert_eq!(m.selected(), Some(1));
        let chat = m.chat_key().map(|key| key.terminal);
        assert_eq!(chat, Some(TerminalId(2)));
        m.navigate(Page::Session);
        assert_eq!(m.selected(), Some(1));
        assert_eq!(m.chat_key().map(|key| key.terminal), chat);
    }

    #[test]
    fn editor_shortcut_preserves_the_rendered_session_and_its_terminal() {
        use rune::{Env, Key, KeyEvent, Mods, Runtime};
        let mut state = crate::State {
            home: home(),
            ..Default::default()
        };
        state.home.open_session(1);
        let mut rt = Runtime::new(
            state,
            crate::view,
            crate::WINDOW,
            Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.set_strict_keys(true);
        rt.frame(0.);
        let shortcut = KeyEvent {
            key: Key::Command('e'),
            mods: Mods {
                cmd: true,
                ..Mods::default()
            },
        };
        assert!(rt.find("home-session-detail").is_some());
        rt.update(|s, tx| assert!(crate::on_key(s, &shortcut, tx)));
        rt.frame(0.01);
        assert!(rt.find("editor-session-terminal").is_some());
        assert!(rt.find("editor-chat-status").is_some());
        crate::test_support::press(&mut rt, "editor-util-activity");
        assert!(rt.find("editor-util-body-activity").is_some());
        rt.update(|s, tx| assert!(crate::on_key(s, &shortcut, tx)));
        rt.frame(0.01);
        assert!(rt.find("home-session-detail").is_some());
        assert_eq!(rt.state.home.selected(), Some(1));
    }

    #[test]
    fn the_editor_from_other_pages_starts_without_a_session() {
        let mut m = home();
        m.open_session(1);
        m.navigate(Page::Notes);
        m.navigate(Page::Editor);
        assert_eq!(m.selected(), None);
        assert!(m.chat_key().is_none());
        assert!(!m.sync_editor());
    }

    #[test]
    fn searching_sessions_keeps_the_editor_chat() {
        let mut m = home();
        m.open_session(1);
        m.navigate(Page::Editor);
        m.search(&mut rune::Tx::default());
        assert_eq!(m.page, Page::Editor);
        assert_eq!(m.selected(), Some(1));
    }

    #[test]
    fn the_editor_follows_saved_preferences_and_the_session_title() {
        let mut m = home();
        m.open_session(1);
        let mut settings = krad_domain::Settings::default();
        settings.editor.minimap = settings.editor.minimap.toggled();
        settings.editor.problem_lens = ProblemLens::Off;
        settings.editor_font.size = Some(krad_domain::FontSize::new(19));
        let expected = settings.editor.minimap;
        m.settings = Load::Ready(crate::features::settings::Model::from_settings(settings));
        assert!(m.sync_editor());
        assert_eq!(m.editor.font_size, Some(krad_domain::FontSize::new(19)));
        assert!(!m.sync_editor());
        m.navigate(Page::Editor);
        assert!(m.sync_editor());
        assert_eq!(m.editor.minimap, expected);
        assert_eq!(m.editor.font_size, Some(krad_domain::FontSize::new(19)));
        assert_ne!(m.editor.minimap, Minimap::default());
        assert_eq!(m.editor.problem_lens, ProblemLens::Off);
        assert_eq!(m.editor.chat_subtitle.as_deref(), Some("Fix the parser"));
        if let Load::Ready(model) = &mut m.settings {
            model.settings.editor_font.size = Some(krad_domain::FontSize::new(32));
        }
        assert!(!m.sync_editor());
        assert_eq!(m.editor.font_size, Some(krad_domain::FontSize::new(19)));
    }

    #[test]
    fn activity_only_includes_the_current_workspaces_session() {
        use krad_domain::{AttentionKind, AttentionTarget, EnvironmentName, Timestamp};
        let mut m = home();
        let notice = |env: &str, id| krad_protocol::AttentionNotice {
            target: AttentionTarget::new(EnvironmentName::new(env.into()), TerminalId(id)),
            title: "Build".into(),
            kind: AttentionKind::Finished,
            at: Timestamp::now(),
        };
        m.bridge.inbox.items = vec![notice("other", 2), notice("local", 9), notice("local", 2)];
        assert_eq!(m.editor_activity(&session()), ["Finished · Build"]);
    }

    fn seeded_git(root: &str) -> std::sync::Arc<krad_domain::GroupGit> {
        std::sync::Arc::new(krad_domain::GroupGit {
            repo_root: PathBuf::from(root),
            status: krad_domain::GitStatus {
                branch: Some("main".into()),
                ..krad_domain::GitStatus::default()
            },
            lines: std::collections::HashMap::new(),
            worktrees: Vec::new(),
            refs: krad_domain::Refs::default(),
        })
    }

    #[test]
    fn without_a_runtime_read_the_project_shows_no_git_even_without_a_session() {
        let mut m = home();
        m.navigate(Page::Notes);
        m.navigate(Page::Editor);
        assert!(m.session_in_editor().is_none());
        m.editor
            .show_git(Path::new("/tmp"), Some(&seeded_git("/tmp")));
        assert!(m.sync_editor());
        assert_eq!(m.editor.git_branch, None);
        assert!(!m.sync_editor());
    }

    #[test]
    fn a_remote_or_relative_project_shows_no_git() {
        let mut m = home();
        m.navigate(Page::Editor);
        if let Load::Ready(profile) = &mut m.profile {
            profile.environments[0].local = false;
        }
        m.editor
            .show_git(Path::new("/tmp"), Some(&seeded_git("/tmp")));
        assert!(m.sync_editor());
        assert_eq!(m.editor.git_branch, None);
        if let Load::Ready(profile) = &mut m.profile {
            profile.environments[0].local = true;
            profile.environments[0].groups[0].root = PathBuf::from("relative");
        }
        m.editor
            .show_git(Path::new("relative"), Some(&seeded_git("relative")));
        assert!(m.sync_editor());
        assert_eq!(m.editor.git_branch, None);
    }

    #[test]
    fn the_drawer_builds_only_the_utility_it_shows() {
        use krad_domain::{AttentionKind, AttentionTarget, EnvironmentName, Timestamp};
        let mut m = home();
        m.bridge.inbox.items = vec![krad_protocol::AttentionNotice {
            target: AttentionTarget::new(EnvironmentName::new("local".into()), TerminalId(2)),
            title: "Build".into(),
            kind: AttentionKind::Finished,
            at: Timestamp::now(),
        }];
        let saved = session();
        let built = |m: &Model| {
            let (terminal, activity) = drawer_contents(m, &saved);
            (terminal.is_some(), activity)
        };
        assert_eq!(built(&m), (true, vec![]));
        m.editor.set_utility_tab(UtilityTab::Activity);
        assert_eq!(built(&m), (false, vec!["Finished · Build".to_owned()]));
        m.editor.set_utility_tab(UtilityTab::Problems);
        assert_eq!(built(&m), (false, vec![]));
        m.editor.set_utility_tab(UtilityTab::Terminal);
        m.editor.toggle_panel();
        assert_eq!(built(&m), (false, vec![]));
    }

    #[test]
    fn the_shell_prefers_the_active_terminal_pane() {
        let mut detail = live_session::Model::default();
        let mut saved = session();
        saved.panes.push(pane(3, NodeKind::Terminal));
        assert_eq!(detail.shell(&saved), Some(0));
        detail.show_shell(TerminalId(3));
        assert_eq!(detail.shell(&saved), Some(2));
        assert_eq!(chat_pane(&detail, &saved), Some(1));
    }

    fn wait_until(
        rt: &mut rune::Runtime<crate::State>,
        ready: impl Fn(&rune::Runtime<crate::State>) -> bool,
        what: &str,
    ) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !ready(rt) {
            assert!(std::time::Instant::now() < deadline, "Missing {what}");
            rt.update(|s, tx| {
                s.home.poll(tx);
            });
            rt.frame(0.01);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn asking_the_agent_fills_the_live_chat_draft_without_sending(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use krad_domain::{AgentPreset, ChatChoice, EnvironmentData, EnvironmentName};
        use rune::{Env, Key, KeyEvent, Mods, Runtime};
        struct Temp(PathBuf);
        impl Drop for Temp {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        const KEPT: &str = "Keep this line";
        const ASK: &str = "editor-ask-1";
        let dir = Temp(std::env::temp_dir().join(format!("rune-ask-{}", krad_domain::new_uuid())));
        let root = dir.0.clone();
        std::fs::create_dir_all(&root)?;
        std::fs::write(
            root.join("bus.txt"),
            "fn publish() {\n    tx.try_send(e);\n}\n",
        )?;
        let mut data = EnvironmentData::empty(EnvironmentName::new("workspace".into()));
        data.add_group(root.clone(), None);
        let mut setup = krad_runtime::RuntimeSetup::default();
        setup.environments.state.environments.push(data);
        let client = krad_client::InProcess::new(krad_runtime::Runtime::start(setup)?);
        let (env, _) = crate::runtime::mutations::create(
            &client,
            "workspace",
            &root,
            AgentPreset::Gateway,
            ChatChoice::default(),
        )?;
        let mut state = crate::State::default();
        state.home.bridge = crate::runtime::bridge::Bridge::for_project(env.clone())?;
        state.home.profile = Load::Ready(Profile {
            environments: vec![env.into()],
            ..Profile::default()
        });
        let mut rt = Runtime::new(
            state,
            crate::view,
            crate::WINDOW,
            Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.set_strict_keys(true);
        rt.frame(0.);
        let shortcut = KeyEvent {
            key: Key::Command('e'),
            mods: Mods {
                cmd: true,
                ..Mods::default()
            },
        };
        wait_until(&mut rt, |rt| rt.find("session-live-chat").is_some(), "chat");
        rt.update(|s, _| s.home.chat.restore_draft(KEPT.into()));
        rt.update(|s, tx| assert!(crate::on_key(s, &shortcut, tx)));
        wait_until(&mut rt, |rt| rt.find("editor-node-0").is_some(), "tree");
        crate::test_support::press(&mut rt, "editor-node-0");
        wait_until(&mut rt, |rt| rt.find("editor-lines-0").is_some(), "bus.txt");
        let problem = live_editor::Problem {
            severity: krad_domain::ProblemSeverity::Warning,
            message: "unused result of `try_send` that must be used".into(),
            path: Some(PathBuf::from("bus.txt")),
            line: Some(2),
        };
        let expected = format!("{KEPT}\n{}", problem.reference());
        rt.update(move |s, _| s.home.editor.problems = vec![problem]);
        rt.frame(0.01);
        crate::test_support::press(&mut rt, ASK);
        assert_eq!(rt.state.home.chat.draft_text(), expected);
        rt.update(|_, tx| assert_eq!(tx.focused(), Some("chat-draft")));
        for _ in 0..20 {
            rt.update(|s, tx| {
                s.home.poll(tx);
            });
            rt.frame(0.01);
        }
        assert_eq!(rt.state.home.chat.draft_text(), expected);
        rt.update(|s, tx| assert!(crate::on_key(s, &shortcut, tx)));
        rt.frame(0.01);
        assert!(!rt.state.home.can_ask_agent());
        rt.update(|s, tx| assert!(!s.home.ask_agent("ignored", tx)));
        assert_eq!(rt.state.home.chat.draft_text(), expected);
        Ok(())
    }
}
