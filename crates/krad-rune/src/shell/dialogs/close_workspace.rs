use super::super::{workspace::action, Load, Menu, Model};
use crate::{
    runtime::bridge::close_workspace::{Target, STALE},
    runtime::profile::Environment,
    ui, Page, State,
};
use rune::{col, row, El, Tx};

pub(in crate::shell) const CLOSE: &str = "Close workspace…";
const CANCEL: &str = "Cancel";
const CONFIRM: &str = "Close workspace";

#[derive(Default)]
pub(in crate::shell) struct Closing {
    target: Option<Target>,
    result: Load<Option<Environment>>,
}

impl Closing {
    pub(in crate::shell) fn pending(&self) -> bool {
        matches!(self.result, Load::Pending(_))
    }
}

impl Model {
    pub(in crate::shell) fn dismiss_workspace_close(&mut self, tx: &mut Tx) {
        if self.workspace_close.pending() {
            return;
        }
        self.workspace_close = Closing::default();
        self.menu = Menu::Closed;
        tx.focus("Workspaces", false);
    }

    pub(in crate::shell) fn can_close_workspace(&self) -> bool {
        self.bridge.connected()
            && !self.bridge.read_only()
            && self.environment().is_some()
            && !self.creation.pending()
            && !self.templates.pending()
            && !self.removal.pending()
            && !self.closing.pending()
            && !self.archive.pending()
            && !self.folder.pending()
            && !self.rename.pending()
            && !self.workspace_close.pending()
    }

    pub(in crate::shell) fn ask_close_workspace(&mut self, tx: &mut Tx) {
        if !self.can_close_workspace() {
            return;
        }
        let target = self.environment().and_then(Target::selected);
        self.workspace_close = Closing {
            result: if target.is_some() {
                Load::Idle
            } else {
                Load::Failed("Move cloud sessions home before closing this workspace.".into())
            },
            target,
        };
        self.menu = Menu::CloseWorkspace;
        tx.focus(CANCEL, true);
    }

    fn submit_workspace_close(&mut self) {
        if self.menu != Menu::CloseWorkspace || !self.can_close_workspace() {
            return;
        }
        let Some(target) = self
            .environment()
            .and_then(Target::selected)
            .filter(|target| Some(target) == self.workspace_close.target.as_ref())
        else {
            self.workspace_close.result = Load::Failed(STALE.into());
            return;
        };
        self.workspace_close.result = if self.drafts.has_workspace_edits(&target.id) {
            Load::Failed("Save or discard open edits in this workspace first.".into())
        } else if self
            .creation
            .has_workspace_draft(&target.id, &self.start_chat)
        {
            Load::Failed("Send or clear new chat drafts in this workspace first.".into())
        } else {
            self.bridge.close_workspace(target, &self.chat)
        };
    }

    pub(in crate::shell) fn poll_workspace_close(&mut self, tx: &mut Tx) -> bool {
        if self.menu != Menu::CloseWorkspace && !self.workspace_close.pending() {
            self.workspace_close.target = None;
            return false;
        }
        if !self.workspace_close.result.poll(tx) {
            return false;
        }
        if matches!(self.workspace_close.result, Load::Failed(_)) {
            self.menu = Menu::CloseWorkspace;
            return true;
        }
        let Closing {
            target: Some(target),
            result: Load::Ready(replacement),
        } = std::mem::take(&mut self.workspace_close)
        else {
            return true;
        };
        if self.menu == Menu::CloseWorkspace {
            self.menu = Menu::Closed;
        }
        let active = self.environment().is_some_and(|env| env.id == target.id);
        if active {
            self.leave_project();
            self.detail.reset_for_session();
        }
        self.creation
            .forget_workspace(&target.id, &mut self.start_chat);
        self.bridge.forget_workspace(&target.id, &mut self.chat);
        self.forget_workspace_navigation(&target.id);
        let Load::Ready(profile) = &mut self.profile else {
            return true;
        };
        let Some(index) = profile
            .environments
            .iter()
            .position(|env| env.id == target.id)
        else {
            return true;
        };
        profile.environments.remove(index);
        if let Some(env) = replacement {
            profile.environments.push(env);
        }
        if active {
            profile.active = 0;
            self.variants.select_environment();
            let group = profile
                .environments
                .first()
                .map_or(0, |env| env.selected_group);
            self.select_group(group);
            self.navigate(Page::Session);
            if self.group().is_some() {
                self.new_chat(tx);
            }
        } else if index < profile.active {
            profile.active -= 1;
        }
        true
    }
}

pub(in crate::shell) fn form(m: &Model) -> El {
    let mut body = col()
        .key("close-workspace-dialog")
        .role("dialog")
        .label(CONFIRM)
        .gap(10.)
        .padding(8.);
    if let Some(target) = &m.workspace_close.target {
        let heading = format!("Close “{}”?", target.name);
        let warning = "This stops terminals and removes the workspace, its sessions and archived chats from Krad. Project files stay on disk.";
        body = body
            .child(super::super::content::caption(&heading, ui::INK).wrap())
            .child(super::super::content::caption(&target.scope(), ui::MUTED).wrap())
            .child(super::super::content::caption(warning, ui::MUTED).wrap());
    }
    if m.workspace_close.pending() {
        return body.child(ui::label("Closing…", ui::MUTED));
    }
    if let Load::Failed(error) = &m.workspace_close.result {
        body = body.child(
            super::super::content::caption(error, ui::MUTED)
                .key("close-workspace-error")
                .role("alert")
                .wrap(),
        );
    }
    body.child(
        row()
            .gap(6.)
            .child(
                action(CANCEL)
                    .on_press(|s: &mut State, tx: &mut Tx| s.home.dismiss_workspace_close(tx)),
            )
            .children(
                (m.workspace_close.target.is_some() && m.can_close_workspace()).then(|| {
                    action(CONFIRM).on_press(|s: &mut State| s.home.submit_workspace_close())
                }),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        runtime::bridge::Bridge,
        shell::{commands, Profile},
        test_support::focused,
        test_support::press,
        WINDOW,
    };
    use krad_domain::{
        EnvironmentData, EnvironmentName, RuntimeState, SessionSpec, DEFAULT_ENVIRONMENT,
    };
    use rune::{Env, Key, KeyEvent, Mods, Runtime};
    use std::time::{Duration, Instant};

    type Result = std::result::Result<(), Box<dyn std::error::Error>>;

    fn scene(envs: Vec<EnvironmentData>, bridge: Bridge) -> Runtime<State> {
        let mut state = State::default();
        state.home.bridge = bridge;
        state.home.profile = Load::Ready(Profile {
            environments: envs.into_iter().map(Environment::from).collect(),
            ..Profile::default()
        });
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
                s.home.poll(tx);
            });
            rt.frame(0.01);
            if rt.state.home.bridge.connected() && !rt.state.home.workspace_close.pending() {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn ask(rt: &mut Runtime<State>) {
        press(rt, "Workspaces");
        press(rt, CLOSE);
        assert_eq!(focused(rt).as_deref(), Some(CANCEL));
    }

    fn workspace(name: &str, root: &std::path::Path) -> EnvironmentData {
        let mut env = EnvironmentData::empty(EnvironmentName::new(name.into()));
        let group = env.add_group(root.to_path_buf(), None);
        env.new_session(Some(group), SessionSpec::default());
        env
    }

    #[test]
    fn closing_from_palette_keeps_the_other_workspace_and_its_draft() -> Result {
        let dir =
            crate::features::palette::TestProject::new("workspace-close", &["code/source.rs"])?;
        let root = dir.0.join("code");
        let file = root.join("source.rs");
        std::fs::write(&file, b"keep me")?;
        let envs = vec![workspace("one", &root), workspace("two", &root)];
        let path = krad_store::LayoutFile::State.path_in(&dir.0);
        let bytes = serde_json::to_vec(&RuntimeState {
            environments: envs.clone(),
            ..RuntimeState::default()
        })?;
        std::fs::write(&path, &bytes)?;
        let conn = crate::runtime::connection::connect_in(&dir.0)?.ok_or("busy")?;
        let mut rt = scene(envs, Bridge::for_client(conn.client.clone())?);
        wait(&mut rt);
        rt.update(|s, tx| {
            s.home.new_chat(tx);
            s.home.start_chat.draft.replace_text("Keep one");
            s.home.select_environment(1);
            s.home.new_chat(tx);
        });
        rt.frame(0.);
        ask(&mut rt);
        press(&mut rt, CANCEL);
        assert_eq!(focused(&rt).as_deref(), Some("Workspaces"));
        ask(&mut rt);
        rt.update(|s, tx| {
            assert!(crate::on_key(
                s,
                &KeyEvent {
                    key: Key::Escape,
                    mods: Mods::NONE
                },
                tx
            ));
        });
        rt.frame(0.01);
        assert!(rt.find("close-workspace-dialog").is_none());
        assert_eq!(focused(&rt).as_deref(), Some("Workspaces"));
        assert_eq!(std::fs::read(&path)?, bytes);
        rt.update(commands::open_palette);
        rt.frame(0.);
        for key in [Key::Text(CONFIRM.into()), Key::Enter] {
            rt.key(KeyEvent {
                key,
                mods: Mods::NONE,
            });
            rt.frame(0.01);
        }
        press(&mut rt, CONFIRM);
        wait(&mut rt);
        assert_eq!(rt.state.home.environment().ok_or("no workspace")?.id, "one");
        assert_eq!(rt.state.home.start_chat.draft.text, "Keep one");
        assert_eq!(focused(&rt).as_deref(), Some("new-chat-draft"));
        drop(rt);
        drop(conn);
        let (layout, _) = crate::runtime::profile::read_layout(&dir.0)?;
        assert_eq!(layout.state.environments.len(), 1);
        assert_eq!(layout.state.environments[0].name.as_str(), "one");
        assert_eq!(layout.state.environments[0].sessions.len(), 1);
        assert_eq!(std::fs::read(file)?, b"keep me");
        Ok(())
    }

    #[test]
    fn closing_the_last_workspace_reopens_an_empty_default() -> Result {
        let dir =
            crate::features::palette::TestProject::new("workspace-last", &["code/source.rs"])?;
        let env = workspace(DEFAULT_ENVIRONMENT, &dir.0.join("code"));
        let path = krad_store::LayoutFile::State.path_in(&dir.0);
        std::fs::write(
            path,
            serde_json::to_vec(&RuntimeState {
                environments: vec![env.clone()],
                ..RuntimeState::default()
            })?,
        )?;
        let conn = crate::runtime::connection::connect_in(&dir.0)?.ok_or("busy")?;
        let mut rt = scene(vec![env], Bridge::for_client(conn.client.clone())?);
        wait(&mut rt);
        ask(&mut rt);
        press(&mut rt, CONFIRM);
        wait(&mut rt);
        assert!(rt.find("Add project").is_some());
        assert!(rt.state.home.group().is_none());
        drop(rt);
        drop(conn);
        let (layout, _) = crate::runtime::profile::read_layout(&dir.0)?;
        assert_eq!(layout.state.environments.len(), 1);
        let saved = &layout.state.environments[0];
        assert_eq!(saved.name.as_str(), DEFAULT_ENVIRONMENT);
        assert_eq!(saved.groups.len(), 0);
        assert_eq!(saved.sessions.len(), 0);
        Ok(())
    }

    #[test]
    fn offline_stale_and_unsent_workspaces_cannot_be_closed() -> Result {
        let env = workspace("one", &std::env::temp_dir());
        let mut offline = scene(vec![env.clone()], Bridge::default());
        press(&mut offline, "Workspaces");
        assert!(offline.find(CLOSE).is_none());
        let mut stale = env.clone();
        stale.title = Some("Stale".into());
        let mut rt = scene(vec![stale], Bridge::for_project(env)?);
        wait(&mut rt);
        rt.update(|s, tx| {
            s.home.new_chat(tx);
            s.home.start_chat.draft.replace_text("Do not lose this");
        });
        rt.frame(0.);
        ask(&mut rt);
        press(&mut rt, CONFIRM);
        assert!(rt.find("close-workspace-error").is_some());
        assert_eq!(rt.state.home.start_chat.draft.text, "Do not lose this");
        press(&mut rt, CANCEL);
        rt.update(|s, _| s.home.start_chat.draft.replace_text(""));
        rt.frame(0.);
        ask(&mut rt);
        press(&mut rt, CONFIRM);
        wait(&mut rt);
        assert!(
            matches!(&rt.state.home.workspace_close.result, Load::Failed(reason) if reason==STALE)
        );
        assert!(rt.state.home.group().is_some());
        Ok(())
    }
}
