use super::super::{Load, Menu, Model};
use crate::{
    runtime::bridge::RenameTarget as Target,
    ui::{self, INK, MUTED, SELECTED},
    State,
};
use krad_domain::TerminalId;
use rune::{col, row, text_input, El, Key, TextEdit, TextStyle, Tx};

pub(in crate::shell) const WORKSPACE: &str = "Rename workspace";
const INPUT: &str = "session-name";
const APPLY: &str = "Rename";

#[derive(Default)]
pub(in crate::shell) struct Rename {
    target: Option<(String, Target)>,
    original: String,
    title: TextEdit,
    result: Load<String>,
}

impl Rename {
    pub(in crate::shell) fn pending(&self) -> bool {
        matches!(self.result, Load::Pending(_))
    }
}

impl Model {
    pub(in crate::shell) fn can_rename(&self) -> bool {
        self.can_create()
            && !self.rename.pending()
            && self
                .group()
                .and_then(|g| g.sessions.get(self.selected()?))
                .is_some_and(|s| s.id.is_some() && !s.panes.iter().any(|pane| pane.cloud))
    }

    pub(crate) fn begin_rename(&mut self, tx: &mut Tx) {
        self.begin_title(None, tx);
    }

    pub(in crate::shell) fn begin_tab_rename(&mut self, pane: TerminalId, tx: &mut Tx) {
        self.begin_title(Some(pane), tx);
    }

    fn begin_title(&mut self, pane: Option<TerminalId>, tx: &mut Tx) {
        self.detail.close_menu();
        if !self.can_rename() {
            return;
        }
        let (Some(env), Some(group), Some(index)) =
            (self.environment(), self.group(), self.selected())
        else {
            return;
        };
        let session = &group.sessions[index];
        let Some(id) = session.id else { return };
        let original = if let Some(tab) = pane {
            let Some(target) = session.panes.iter().find(|p| p.id == tab) else {
                return;
            };
            &target.title
        } else {
            &session.title
        };
        self.edit_title(
            env.id.clone(),
            Target::Session { id, pane },
            original.clone(),
            tx,
        );
    }

    pub(in crate::shell) fn can_rename_workspace(&self) -> bool {
        self.bridge.connected()
            && !self.bridge.read_only()
            && self.environment().is_some()
            && !self.rename.pending()
            && !self.folder.pending()
    }

    pub(in crate::shell) fn rename_workspace(&mut self, tx: &mut Tx) {
        if let Some(env) = self.environment().filter(|_| self.can_rename_workspace()) {
            self.edit_title(env.id.clone(), Target::Workspace, env.name.clone(), tx);
        }
    }

    fn edit_title(&mut self, environment: String, target: Target, original: String, tx: &mut Tx) {
        let mut title = TextEdit::new(&original);
        title.anchor = 0;
        title.focus = title.text.len();
        self.rename = Rename {
            target: Some((environment, target)),
            original,
            title,
            result: Load::Idle,
        };
        self.menu = Menu::Rename;
        tx.focus(INPUT, false);
    }

    fn submit_rename(&mut self) {
        let form = &mut self.rename;
        if form.pending() || self.menu != Menu::Rename {
            return;
        }
        let Some((env, target)) = &form.target else {
            return;
        };
        if form.title.text.trim() == form.original {
            self.menu = Menu::Closed;
            return;
        }
        form.result = self
            .bridge
            .rename_title(env, *target, &form.original, &form.title.text);
    }

    pub(in crate::shell) fn poll_rename(&mut self, tx: &mut Tx) -> bool {
        if !self.rename.result.poll(tx) {
            return false;
        }
        if matches!(self.rename.result, Load::Failed(_)) {
            self.menu = Menu::Rename;
            return true;
        }
        let form = std::mem::take(&mut self.rename);
        if self.menu == Menu::Rename {
            self.menu = Menu::Closed;
        }
        let (Some((name, target)), Load::Ready(title), Load::Ready(profile)) =
            (form.target, form.result, &mut self.profile)
        else {
            return true;
        };
        let Some(env) = profile.environments.iter_mut().find(|env| env.id == name) else {
            return true;
        };
        let Target::Session { id, pane } = target else {
            env.name = title;
            return true;
        };
        for group in &mut env.groups {
            if let Some(session) = group.sessions.iter_mut().find(|s| s.id == Some(id)) {
                update_title(session, pane, &title);
            }
            if pane.is_some() {
                continue;
            }
            if let Some(review) = group.reviews.iter_mut().find(|r| r.session == Some(id)) {
                review.title.clone_from(&title);
            }
        }
        self.creation.rename(&name, id, pane, &title);
        true
    }
}

pub(in crate::shell) fn update_title(
    session: &mut crate::runtime::profile::Session,
    pane: Option<TerminalId>,
    title: &str,
) {
    if let Some(id) = pane {
        if let Some(target) = session.panes.iter_mut().find(|p| p.id == id) {
            title.clone_into(&mut target.title);
        }
    } else {
        title.clone_into(&mut session.title);
    }
    refresh_detail(session);
}

pub(in crate::shell) fn refresh_detail(session: &mut crate::runtime::profile::Session) {
    if let Some(pane) = session
        .panes
        .iter()
        .find(|p| Some(p.id) == session.last_chat)
        .or_else(|| session.panes.first())
    {
        if pane.title == session.title {
            session.detail.clear();
        } else {
            session.detail.clone_from(&pane.title);
        }
    } else {
        session.detail.clear();
    }
}

pub(in crate::shell) fn form(m: &Model) -> El {
    let pending = m.rename.pending();
    let (heading, label) = match &m.rename.target {
        Some((_, Target::Workspace)) => (WORKSPACE, "Workspace name"),
        Some((_, Target::Session { pane: Some(_), .. })) => ("Rename tab", "Tab name"),
        _ => ("Rename session", "Session name"),
    };
    let mut body = col()
        .key("session-rename-form")
        .gap(10.)
        .padding(8.)
        .child(ui::label(heading, INK))
        .child(
            text_input(&m.rename.title, TextStyle::new(14., 400.))
                .key(INPUT)
                .label(label)
                .single_line()
                .read_only(pending)
                .h(36.)
                .px(8.)
                .radius(6.)
                .fill(crate::ui::theme::color(ui::BACKDROP))
                .color(crate::ui::theme::color(INK))
                .on_edit(|s: &mut State| &mut s.home.rename.title)
                .on_input_key(|s: &mut State, event, _| {
                    if event.key != Key::Enter {
                        return false;
                    }
                    s.home.submit_rename();
                    true
                }),
        );
    if let Load::Failed(error) = &m.rename.result {
        body = body.child(
            super::super::content::caption(error, MUTED)
                .key("rename-error")
                .role("alert")
                .wrap(),
        );
    }
    if pending {
        return body.child(ui::label("Renaming…", MUTED));
    }
    body.child(
        row()
            .gap(6.)
            .child(
                super::super::workspace::action("Cancel")
                    .on_press(|s: &mut State| s.home.menu = Menu::Closed),
            )
            .child(
                super::super::workspace::action(APPLY)
                    .fill(crate::ui::theme::color(SELECTED))
                    .on_press(|s: &mut State| s.home.submit_rename()),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        runtime::bridge::Bridge,
        shell::{commands, Profile},
        test_support::press,
        Page, WINDOW,
    };
    use krad_domain::{EnvironmentData, EnvironmentName, RuntimeState, SessionSpec};
    use rune::{Env, KeyEvent, Mods, Runtime};
    use std::time::{Duration, Instant};

    type Result = std::result::Result<(), Box<dyn std::error::Error>>;

    fn scene(env: EnvironmentData, bridge: Bridge) -> Runtime<State> {
        let mut state = State::default();
        state.home.profile = Load::Ready(Profile {
            environments: vec![env.into()],
            ..Profile::default()
        });
        state.home.bridge = bridge;
        state.home.page = Page::NewChat;
        state.home.start_chat.draft.replace_text("Keep the draft");
        let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
        rt.set_strict_keys(true);
        rt.set_system_reduced_motion(true);
        rt.frame(0.);
        rt
    }

    fn wait(rt: &mut Runtime<State>) {
        let start = Instant::now();
        loop {
            rt.update(|s, tx| {
                s.home.bridge.poll(&mut s.home.chat, None, true);
                s.home.poll_rename(tx);
            });
            rt.frame(0.01);
            if rt.state.home.bridge.connected() && !rt.state.home.rename.pending() {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn key(rt: &mut Runtime<State>, key: Key) {
        rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        rt.frame(0.01);
    }

    #[test]
    fn rename_workspace_from_menu_and_palette_preserves_identity_after_restart() -> Result {
        let dir =
            crate::features::palette::TestProject::new("rename-workspace", &["code/main.rs"])?;
        let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
        let root = dir.0.join("code");
        let group = env.add_group(root.clone(), None);
        let id = env.new_session(Some(group), SessionSpec::default());
        let path = krad_store::LayoutFile::State.path_in(&dir.0);
        let bytes = serde_json::to_vec(&RuntimeState {
            environments: vec![env.clone()],
            ..RuntimeState::default()
        })?;
        std::fs::write(&path, &bytes)?;
        let conn = crate::runtime::connection::connect_in(&dir.0)?.ok_or("busy")?;
        let mut rt = scene(env, Bridge::for_client(conn.client.clone())?);
        wait(&mut rt);
        press(&mut rt, "Workspaces");
        press(&mut rt, WORKSPACE);
        key(&mut rt, Key::Text("Cancelled".into()));
        press(&mut rt, "Cancel");
        assert_eq!(std::fs::read(&path)?, bytes);
        rt.update(commands::open_palette);
        rt.frame(0.01);
        key(&mut rt, Key::Text(WORKSPACE.into()));
        key(&mut rt, Key::Enter);
        assert!(rt.find(INPUT).is_some());
        key(&mut rt, Key::Text("   ".into()));
        key(&mut rt, Key::Enter);
        assert!(rt.find("rename-error").is_some());
        rt.update(|s, _| s.home.rename.title.replace_text("  Studio  "));
        rt.frame(0.01);
        key(&mut rt, Key::Enter);
        wait(&mut rt);
        assert_eq!(
            rt.state.home.environment().ok_or("workspace")?.name,
            "Studio"
        );
        assert_eq!(rt.state.home.start_chat.draft.text, "Keep the draft");
        drop(rt);
        drop(conn);
        let (layout, _) = crate::runtime::profile::read_layout(&dir.0)?;
        let saved = &layout.state.environments[0];
        assert_eq!(saved.name.as_str(), "office");
        assert_eq!(saved.display_name(), "Studio");
        assert_eq!(saved.groups[0].root, root);
        assert_eq!(saved.sessions[0].id, id);
        Ok(())
    }

    #[test]
    fn rename_workspace_requires_a_connection_and_rejects_stale_titles() -> Result {
        let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
        let mut offline = scene(env.clone(), Bridge::default());
        press(&mut offline, "Workspaces");
        assert!(offline.find(WORKSPACE).is_none());
        let bridge = Bridge::for_project(env.clone())?;
        env.title = Some("Outdated".into());
        let mut rt = scene(env, bridge);
        wait(&mut rt);
        press(&mut rt, "Workspaces");
        press(&mut rt, WORKSPACE);
        key(&mut rt, Key::Text("Unexpected".into()));
        press(&mut rt, APPLY);
        wait(&mut rt);
        assert!(rt.find("rename-error").is_some());
        assert_eq!(rt.state.home.rename.title.text, "Unexpected");
        Ok(())
    }
}
