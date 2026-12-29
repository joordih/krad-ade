use super::super::{workspace::action, Load, Menu, Model};
use crate::{
    runtime::bridge::remove_project::{Project, RemovalKind, STALE},
    ui, Page, State,
};
use rune::{col, row, El, Tx};

pub(in crate::shell) const REMOVE: &str = "Remove project…";
pub(in crate::shell) const WORKTREE: &str = "Remove worktree…";
const DELETE: &str = "Remove worktree";
const CANCEL: &str = "Cancel";
const REMOVE_GROUP: &str = "Remove group…";
const CLOSE_GROUP: &str = "Close project…";
const CLOSE: &str = "Close project";
const CONFIRM: &str = "Remove project";

#[derive(Default)]
pub(in crate::shell) struct Removal {
    project: Option<Project>,
    from_sidebar: bool,
    kind: RemovalKind,
    result: Load<()>,
}

impl Removal {
    pub(in crate::shell) fn error(&self) -> Option<&str> {
        if let Load::Failed(message) = &self.result {
            if self.kind == RemovalKind::Worktree
                && message.contains("contains modified or untracked files")
            {
                return Some("Git found local changes. Commit them or stash them with any untracked files, then try again.");
            }
            Some(message)
        } else {
            None
        }
    }

    pub(in crate::shell) fn pending(&self) -> bool {
        matches!(self.result, Load::Pending(_))
    }
}

impl Model {
    pub(in crate::shell) fn can_remove_project(&self) -> bool {
        self.can_close_workspace()
            && self
                .group()
                .is_some_and(|group| group.id.is_some() && krad_domain::is_rooted(&group.root))
    }

    pub(in crate::shell) fn can_remove_worktree(&self) -> bool {
        self.can_remove_project()
            && self.environment().is_some_and(|env| env.local)
            && self.group().is_some_and(|group| {
                group.worktree.is_some() && krad_domain::parse_wsl_path(&group.root).is_none()
            })
    }

    pub(in crate::shell) fn group_menu(
        &mut self,
        id: krad_domain::GroupId,
        x: f32,
        y: f32,
        tx: &mut Tx,
    ) {
        let Some(project) = self.removal_target(id) else {
            return;
        };
        self.removal = Removal {
            project: Some(project),
            from_sidebar: true,
            ..Removal::default()
        };
        self.chat.close_popovers();
        self.detail.close_menu();
        self.menu = Menu::GroupRail { x, y };
        tx.focus(CLOSE_GROUP, false);
    }

    fn removal_target(&self, id: krad_domain::GroupId) -> Option<Project> {
        if !self.can_close_workspace() {
            return None;
        }
        let env = self.environment()?;
        Project::selected(env, env.groups.iter().find(|g| g.id == Some(id))?)
    }

    fn removal_group(&self) -> Option<&crate::runtime::profile::Group> {
        let target = self.removal.project.as_ref()?;
        self.environment()
            .filter(|env| env.id == target.workspace)?
            .groups
            .iter()
            .find(|g| g.id == Some(target.group))
    }

    pub(in crate::shell) fn ask_remove_project(&mut self, tx: &mut Tx) {
        self.ask_removal(RemovalKind::Project, tx);
    }

    pub(in crate::shell) fn ask_remove_worktree(&mut self, tx: &mut Tx) {
        if self.can_remove_worktree() {
            self.ask_removal(RemovalKind::Worktree, tx);
        }
    }

    fn ask_removal(&mut self, kind: RemovalKind, tx: &mut Tx) {
        if self.removal.pending() {
            return;
        }
        let project = self.group().and_then(|g| self.removal_target(g.id?));
        self.removal = Removal {
            kind,
            from_sidebar: false,
            result: if project.is_some() {
                Load::Idle
            } else {
                Load::Failed("Only projects without cloud sessions can be removed.".into())
            },
            project,
        };
        self.menu = Menu::RemoveProject;
        tx.focus(CANCEL, true);
    }

    pub(in crate::shell) fn dismiss_removal(&mut self, tx: &mut Tx) {
        if self.removal.pending() {
            return;
        }
        let origin = self
            .removal
            .project
            .as_ref()
            .filter(|_| self.removal.from_sidebar)
            .and_then(|target| {
                self.environment()
                    .filter(|env| env.id == target.workspace)?
                    .groups
                    .iter()
                    .position(|g| g.id == Some(target.group))
            });
        self.removal = Removal::default();
        self.menu = Menu::Closed;
        if let Some(index) = origin {
            tx.focus(format!("project-{index}"), false);
        } else {
            tx.focus("Workspaces", false);
        }
    }

    fn confirm_removal(&mut self) {
        if self.menu != Menu::RemoveProject || self.removal.pending() {
            return;
        }
        let Some(target) = self
            .removal
            .project
            .as_ref()
            .filter(|project| {
                self.removal.from_sidebar
                    || self
                        .group()
                        .is_some_and(|group| group.id == Some(project.group))
            })
            .and_then(|project| self.removal_target(project.group))
            .filter(|target| Some(target) == self.removal.project.as_ref())
        else {
            self.removal.result = Load::Failed(STALE.into());
            return;
        };
        self.removal.result = if self.drafts.has_open_edits(&target.workspace, &target.root) {
            Load::Failed("Save or discard open edits in this project first.".into())
        } else if self.creation.has_project_draft(&target, &self.start_chat) {
            Load::Failed("Send or clear the new chat draft first.".into())
        } else {
            self.bridge
                .remove_project(target, &self.chat, self.removal.kind)
        };
    }

    pub(in crate::shell) fn poll_removal(&mut self, tx: &mut Tx) -> bool {
        if !self.removal.result.poll(tx) {
            return false;
        }
        if matches!(self.removal.result, Load::Failed(_)) {
            self.menu = Menu::RemoveProject;
            return true;
        }
        let removal = std::mem::take(&mut self.removal);
        let Some(target) = removal.project else {
            return true;
        };
        if self.menu == Menu::RemoveProject {
            self.menu = Menu::Closed;
        }
        self.forget_removed_group(&target.workspace, target.group, &target.root);
        if removal.kind != RemovalKind::Close {
            self.forget_group_archive(&target.workspace, target.group);
        }
        true
    }

    pub(in crate::shell) fn forget_removed_group(
        &mut self,
        workspace: &str,
        id: krad_domain::GroupId,
        root: &std::path::Path,
    ) {
        let active = self.environment().is_some_and(|env| env.id == workspace);
        let selected = active
            && self
                .group()
                .is_some_and(|g| g.id == Some(id) && g.root == root);
        if selected {
            self.select_group(0);
            if self.page != Page::Variants {
                self.navigate(Page::Session);
            }
        }
        self.creation.forget_project(workspace, root);
        self.forget_project_navigation(workspace, root);
        let Load::Ready(profile) = &mut self.profile else {
            return;
        };
        let Some(env) = profile.environments.iter_mut().find(|e| e.id == workspace) else {
            return;
        };
        if let Some(index) = env
            .groups
            .iter()
            .position(|g| g.id == Some(id) && g.root == root)
        {
            env.groups.remove(index);
            if active && index < self.group {
                self.group -= 1;
            }
            env.selected_group = match env.selected_group.cmp(&index) {
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Less => env.selected_group,
                std::cmp::Ordering::Greater => env.selected_group - 1,
            };
            env.variants.forget_group(id);
        }
    }

    pub(in crate::shell) fn forget_group_archive(
        &mut self,
        workspace: &str,
        id: krad_domain::GroupId,
    ) {
        let Load::Ready(profile) = &mut self.profile else {
            return;
        };
        if let Some(env) = profile.environments.iter_mut().find(|e| e.id == workspace) {
            std::sync::Arc::make_mut(&mut env.archive).forget_group(id);
        }
    }
}

pub(in crate::shell) const GROUP_ACTIONS: [(&str, RemovalKind, u32); 2] = [
    (CLOSE_GROUP, RemovalKind::Close, ui::tokens::FG),
    (
        REMOVE_GROUP,
        RemovalKind::Project,
        super::super::sidebar::FAILED,
    ),
];

pub(in crate::shell) fn group_actions(m: &Model, popup: El) -> El {
    use super::super::content::{caption, item};
    let Some(group) = m.removal_group() else {
        return popup.child(caption("Group no longer available", ui::MUTED));
    };
    let place = crate::runtime::extensions::MenuPlace::Group {
        name: group.name.clone(),
        root: group.root.clone(),
    };
    popup
        .child(
            caption(&group.name, ui::MUTED)
                .px(10.)
                .h(super::super::sidebar::ROW)
                .truncate_fade(),
        )
        .children(GROUP_ACTIONS.map(|(name, kind, color)| {
            item(false)
                .key(name)
                .role("menuitem")
                .label(name)
                .press_on_return()
                .child(caption(name, color))
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    s.home.removal.kind = kind;
                    s.home.menu = Menu::RemoveProject;
                    tx.focus(CANCEL, true);
                })
        }))
        .children(super::super::extensions::menus::entries(m, &place))
}

pub(in crate::shell) fn form(m: &Model) -> El {
    let deleting = m.removal.kind == RemovalKind::Worktree;
    let closing = m.removal.kind == RemovalKind::Close;
    let confirm = match m.removal.kind {
        RemovalKind::Project => CONFIRM,
        RemovalKind::Close => CLOSE,
        RemovalKind::Worktree => DELETE,
    };
    let mut body = col()
        .key("remove-project-dialog")
        .role("dialog")
        .label(confirm)
        .gap(10.)
        .padding(8.);
    if let Some(target) = &m.removal.project {
        let (question, warning) = if deleting {
            ("Delete this worktree folder?", "Git will remove this folder, including ignored files. The branch stays in Git. This also closes terminals and removes sessions, archived chats and variant history.")
        } else if closing {
            ("Close this project?", "This stops its agents and terminals and takes it out of the sidebar. Its chats stay in the history: add the same folder to this workspace to see them again. Variant history is removed. Files on disk stay in place.")
        } else if m.environment().is_some_and(|env| {
            m.variants.runs(env).all().iter().any(|run| {
                run.variants.iter().any(|v| {
                    !v.status.is_closed()
                        && v.worktree.as_ref().is_some_and(|tree| {
                            tree.group == target.group && tree.path == target.root
                        })
                })
            })
        }) {
            ("Remove variant group?", "This discards the attempt from comparison and removes its sessions and archived chats. The Git branch and files stay on disk.")
        } else {
            ("Remove project from workspace?", "This stops its agents, closes terminals and removes the project’s sessions, archived chats and variant history. Files on disk stay in place.")
        };
        body =
            body.child(super::super::content::caption(question, ui::INK).wrap())
                .children(m.removal_group().map(|group| {
                    super::super::content::caption(&group.name, ui::INK).wrap_anywhere()
                }))
                .children(target.origin.as_ref().filter(|_| deleting).map(|origin| {
                    super::super::content::caption(&origin.branch, ui::INK).wrap_anywhere()
                }))
                .child(
                    super::super::content::caption(&target.root.display().to_string(), ui::MUTED)
                        .key("remove-project-path")
                        .wrap_anywhere(),
                )
                .child(super::super::content::caption(warning, ui::MUTED).wrap());
    }
    if m.removal.pending() {
        let progress = if closing { "Closing…" } else { "Removing…" };
        return body.child(ui::label(progress, ui::MUTED));
    }
    if let Some(error) = m.removal.error() {
        body = body.child(
            super::super::content::caption(error, ui::MUTED)
                .key("remove-project-error")
                .role("alert")
                .wrap_anywhere(),
        );
    }
    body.child(
        row()
            .gap(6.)
            .child(ui::widgets::space())
            .child(action(CANCEL).on_press(|s: &mut State, tx: &mut Tx| s.home.dismiss_removal(tx)))
            .children(
                m.removal
                    .project
                    .is_some()
                    .then(|| action(confirm).on_press(|s: &mut State| s.home.confirm_removal())),
            ),
    )
}

#[cfg(test)]
#[path = "../../../tests/flows/shell_workspace/group_actions.rs"]
mod group_actions;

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
        ArchivedSession, ArchivedSessionId, EnvironmentData, EnvironmentName, RuntimeState,
        SessionSpec,
    };
    use rune::{Env, Key, KeyEvent, Mods, Runtime};
    use std::time::{Duration, Instant, SystemTime};

    type Result = std::result::Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn dirty_worktree_explains_how_to_keep_changes_without_suggesting_force() {
        let error = "fatal: tree contains modified or untracked files, use --force to delete it";
        let mut removal = Removal {
            kind: RemovalKind::Worktree,
            result: Load::Failed(error.into()),
            ..Removal::default()
        };
        assert!(removal
            .error()
            .is_some_and(|text| text.contains("stash") && !text.contains("--force")));
        removal.result = Load::Failed("Worktree is locked".into());
        assert_eq!(removal.error(), Some("Worktree is locked"));
    }

    pub(super) fn scene(env: EnvironmentData, bridge: Bridge) -> Runtime<State> {
        let mut state = State::default();
        state.home.bridge = bridge;
        state.home.profile = Load::Ready(Profile {
            environments: vec![env.into()],
            ..Profile::default()
        });
        let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
        rt.set_strict_keys(true);
        rt.set_system_reduced_motion(true);
        rt.frame(0.);
        rt
    }

    pub(super) fn wait(rt: &mut Runtime<State>) {
        let start = Instant::now();
        loop {
            rt.update(|s, tx| {
                s.home.poll(tx);
            });
            rt.frame(0.01);
            if rt.state.home.bridge.connected() && !rt.state.home.removal.pending() {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn remove_project_confirms_before_closing_and_keeps_files_and_neighbors() -> Result {
        let dir = crate::features::palette::TestProject::new(
            "remove-project",
            &["first/source.rs", "second/main.rs"],
        )?;
        let root = dir.0.join("first");
        let file = root.join("source.rs");
        std::fs::write(&file, b"keep me")?;
        let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
        let first = env.add_group(root, None);
        let second = env.add_group(dir.0.join("second"), None);
        let removed = env.new_session(Some(first), SessionSpec::default());
        let kept = env.new_session(Some(second), SessionSpec::default());
        for group in [first, second] {
            env.archive.sessions.push(ArchivedSession {
                id: ArchivedSessionId(group.as_u64()),
                group,
                name: "Archived".into(),
                look: krad_domain::SessionLook::default(),
                closed: SystemTime::now(),
                chats: Vec::new(),
                shells: Vec::new(),
                files: Vec::new(),
                lead: None,
                workers: Vec::new(),
                cloud: None,
            });
        }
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
        press(&mut rt, REMOVE);
        assert_eq!(focused(&rt).as_deref(), Some(CANCEL));
        press(&mut rt, CANCEL);
        assert_eq!(std::fs::read(&path)?, bytes);
        rt.update(commands::open_palette);
        rt.frame(0.);
        for key in [Key::Text("Remove project".into()), Key::Enter] {
            rt.key(KeyEvent {
                key,
                mods: Mods::NONE,
            });
            rt.frame(0.01);
        }
        press(&mut rt, CONFIRM);
        wait(&mut rt);
        assert!(rt.find("remove-project-error").is_none());
        assert_eq!(rt.state.home.group().and_then(|g| g.id), Some(second));
        drop(rt);
        drop(conn);
        let (layout, _) = crate::runtime::profile::read_layout(&dir.0)?;
        let saved = &layout.state.environments[0];
        assert!(saved.group(first).is_none());
        assert!(saved.session(removed).is_none());
        assert!(saved.session(kept).is_some());
        assert_eq!(saved.archive.sessions.len(), 1);
        assert_eq!(saved.archive.sessions[0].group, second);
        assert_eq!(std::fs::read(file)?, b"keep me");
        Ok(())
    }

    #[test]
    fn a_project_with_a_working_agent_can_be_removed() -> Result {
        let dir = crate::features::palette::TestProject::new("remove-working", &["source.rs"])?;
        let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
        let group = env.add_group(dir.0.clone(), None);
        let mut setup = krad_runtime::RuntimeSetup::default();
        setup.environments.state.environments.push(env);
        let client = krad_client::InProcess::new(krad_runtime::Runtime::start(setup)?);
        let (mut env, terminal) = crate::runtime::mutations::create(
            &client,
            "office",
            &dir.0,
            krad_domain::AgentPreset::Gateway,
            krad_domain::ChatChoice::default(),
        )?;
        let working: krad_domain::EnvironmentEdit = krad_domain::NodeEdit::Set {
            terminal,
            field: krad_domain::NodeField::State(krad_domain::AgentState::Working),
        }
        .into();
        crate::runtime::mutations::edit(&client, &env, working.clone())?;
        env.edit(&working);
        let mut rt = scene(env, Bridge::for_client(client.clone())?);
        wait(&mut rt);
        press(&mut rt, "Workspaces");
        press(&mut rt, REMOVE);
        press(&mut rt, CONFIRM);
        wait(&mut rt);
        assert_eq!(rt.state.home.removal.error(), None);
        let snapshot = client
            .handle()
            .snapshot(krad_protocol::Scope::Runtime)
            .wait_timeout(Duration::from_secs(5))?;
        assert!(snapshot.environments[0].group(group).is_none());
        Ok(())
    }

    #[test]
    fn stale_and_disconnected_project_removals_do_not_run() -> Result {
        let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
        let id = env.add_group(std::env::temp_dir(), None);
        let mut offline = scene(env.clone(), Bridge::default());
        press(&mut offline, "Workspaces");
        assert!(offline.find(REMOVE).is_none());
        let mut old = env.clone();
        old.groups[0].root.push("different");
        let mut rt = scene(old, Bridge::for_project(env)?);
        wait(&mut rt);
        press(&mut rt, "Workspaces");
        press(&mut rt, REMOVE);
        press(&mut rt, CONFIRM);
        wait(&mut rt);
        assert!(rt.find("remove-project-error").is_some());
        assert_eq!(rt.state.home.group().and_then(|g| g.id), Some(id));
        Ok(())
    }

    #[test]
    fn removal_preserves_unsent_drafts_and_open_edits() -> Result {
        let dir = crate::features::palette::TestProject::new("remove-draft", &["source.rs"])?;
        let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
        let id = env.add_group(dir.0.clone(), None);
        let mut rt = scene(env.clone(), Bridge::for_project(env)?);
        wait(&mut rt);
        rt.update(|s, tx| {
            s.home.new_chat(tx);
            s.home.start_chat.draft.replace_text("Keep my input");
        });
        rt.frame(0.);
        for _ in 0..2 {
            press(&mut rt, "Workspaces");
            press(&mut rt, REMOVE);
            press(&mut rt, CONFIRM);
            assert!(rt.find("remove-project-error").is_some());
            assert_eq!(rt.state.home.group().and_then(|g| g.id), Some(id));
            press(&mut rt, CANCEL);
            if !rt.state.home.start_chat.draft.text.is_empty() {
                assert_eq!(rt.state.home.start_chat.draft.text, "Keep my input");
                rt.update(|s, _| {
                    s.home.start_chat.draft.replace_text("");
                    s.home.drafts.edit(std::path::Path::new("source.rs"));
                });
                rt.frame(0.);
            }
        }
        Ok(())
    }

    #[test]
    fn an_unsent_background_chat_blocks_removing_the_last_project() -> Result {
        let dir = crate::features::palette::TestProject::new("remove-chat", &["source.rs"])?;
        let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
        let group = env.add_group(dir.0.clone(), None);
        let mut setup = krad_runtime::RuntimeSetup::default();
        setup.environments.state.environments.push(env);
        let client = krad_client::InProcess::new(krad_runtime::Runtime::start(setup)?);
        let (env, terminal) = crate::runtime::mutations::create(
            &client,
            "office",
            &dir.0,
            krad_domain::AgentPreset::Gateway,
            krad_domain::ChatChoice::default(),
        )?;
        let chat = krad_protocol::AgentRef {
            environment: env.name.clone(),
            terminal,
        };
        let mut rt = scene(env, Bridge::for_client(client.clone())?);
        rt.update(|s, tx| {
            s.home.new_chat(tx);
            s.home
                .bridge
                .recover(chat, "Keep this".into(), "Not sent".into());
        });
        wait(&mut rt);
        press(&mut rt, "Workspaces");
        press(&mut rt, REMOVE);
        press(&mut rt, CONFIRM);
        wait(&mut rt);
        assert!(
            matches!(&rt.state.home.removal.result, Load::Failed(reason) if reason.contains("unsent chat"))
        );
        press(&mut rt, CANCEL);
        rt.update(|s, tx| {
            s.home.open_in_group(0, 0);
            s.home.poll(tx);
        });
        assert_eq!(rt.state.home.chat.draft_text(), "Keep this");
        let snapshot = client
            .handle()
            .snapshot(krad_protocol::Scope::Runtime)
            .wait_timeout(Duration::from_secs(5))?;
        assert!(snapshot.environments[0].group(group).is_some());
        Ok(())
    }
}
