pub(in crate::shell) mod machines;
pub(in crate::shell) mod menu;
use super::super::{Load, Menu, Model};
use crate::{
    features::palette::{self, Outcome},
    runtime::profile::Environment,
    ui::{self, INK, MUTED, SELECTED},
    Page, State,
};
use krad_domain::{
    parse_wsl_path, wsl_linux_path, wsl_unc_path, ExtensionMachine, Host, WslDistro,
};
pub(in crate::shell) use menu::picker;
use rune::{col, row, text_input, El, Key, TextEdit, TextStyle, Tx};
use std::{path::PathBuf, sync::Arc};

const PATH: &str = "workspace-folder-path";
const BROWSE: &str = "Browse…";
const NEW: &str = "New workspace";
const WORKTREE: &str = "New worktree…";
const CREATE: &str = "Create worktree";
const BRANCH: &str = "Worktree name";
const ADD: &str = "Add project";
const NEW_WSL: &str = "New WSL workspace";
const WSL_START: &str = "/home";
const NO_DISTROS: &str = "No WSL distribution is installed. Install one with wsl --install.";
const CHOOSE_DISTRO: &str = "Choose a WSL distribution.";
const OTHER_DISTRO: &str = "Select a folder of that WSL distribution.";

#[derive(Default)]
enum Place {
    #[default]
    Here,
    Wsl {
        distros: Load<Vec<WslDistro>>,
        chosen: Option<WslDistro>,
    },
    Machine(Box<machines::Machines>),
    Connected(Host),
}

#[derive(Default)]
pub(in crate::shell) struct Folder {
    path: TextEdit,
    owner: Arc<()>,
    workspace: Option<String>,
    source: Option<PathBuf>,
    place: Place,
    result: Load<(Environment, PathBuf)>,
}

impl Folder {
    pub(in crate::shell) fn pending(&self) -> bool {
        matches!(self.result, Load::Pending(_))
            || matches!(&self.place, Place::Machine(machines) if machines.is_pending())
    }

    fn distro(&self) -> Option<&WslDistro> {
        match &self.place {
            Place::Here | Place::Machine(_) | Place::Connected(_) => None,
            Place::Wsl { chosen, .. } => chosen.as_ref(),
        }
    }

    const fn is_wsl(&self) -> bool {
        matches!(self.place, Place::Wsl { .. })
    }

    const fn is_local(&self) -> bool {
        matches!(self.place, Place::Here)
    }

    fn poll_distros(&mut self, tx: &mut Tx) -> bool {
        let Place::Wsl { distros, chosen } = &mut self.place else {
            return false;
        };
        if !distros.poll(tx) {
            return false;
        }
        if let (Load::Ready(found), None) = (&*distros, &*chosen) {
            *chosen = found.first().cloned();
        }
        true
    }

    fn picked(&self, path: PathBuf) -> Result<String, String> {
        match self.distro() {
            Some(distro) => {
                wsl_linux_path(distro.as_str(), &path).ok_or_else(|| OTHER_DISTRO.to_owned())
            }
            None => path
                .into_os_string()
                .into_string()
                .map_err(|_| "The selected path is not UTF-8.".to_owned()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FolderAction {
    NewWorktree,
    AddProject,
    NewWorkspace,
    NewWslWorkspace,
}

impl FolderAction {
    pub(in crate::shell) fn title(self) -> &'static str {
        match self {
            Self::NewWorktree => WORKTREE,
            Self::AddProject => ADD,
            Self::NewWorkspace => NEW,
            Self::NewWslWorkspace => NEW_WSL,
        }
    }

    pub(in crate::shell) fn detail(self) -> &'static str {
        match self {
            Self::NewWorktree => "Create a branch in a separate folder",
            Self::AddProject => "Open a folder in this workspace",
            Self::NewWorkspace => "Create a workspace from a local folder",
            Self::NewWslWorkspace => "Work inside a WSL distribution on this computer",
        }
    }
}

impl Model {
    pub(in crate::shell) fn can_open_folder(&self) -> bool {
        self.bridge.connected()
            && !self.bridge.read_only()
            && !self.folder.pending()
            && !self.workspace_close.pending()
            && !self.removal.pending()
    }

    pub(in crate::shell) fn folder_actions(&self) -> impl Iterator<Item = FolderAction> + '_ {
        [
            FolderAction::AddProject,
            FolderAction::NewWorkspace,
            FolderAction::NewWslWorkspace,
            FolderAction::NewWorktree,
        ]
        .into_iter()
        .filter(|action| {
            self.can_open_folder()
                && match action {
                    FolderAction::NewWorkspace => true,
                    FolderAction::NewWslWorkspace => cfg!(windows),
                    FolderAction::AddProject => self.environment().is_some_and(|env| {
                        env.local
                            || self.distro_of(env).is_some()
                            || (self.machine_of(env).is_some() && self.ssh_ready(env))
                    }),
                    FolderAction::NewWorktree => {
                        self.local_project().is_some_and(|(env, group)| {
                            krad_domain::parse_wsl_path(&group.root).is_none()
                                && self.bridge.project_git(&env.id, &group.root).is_some()
                        })
                    }
                }
        })
    }

    pub(in crate::shell) fn folder_controls(&self, palette: &mut palette::Model) {
        for action in self.folder_actions() {
            palette.add_control(
                action.title(),
                action.detail(),
                "",
                Outcome::OpenFolder(action),
            );
        }
    }

    pub(in crate::shell) fn choose_folder(&mut self, action: FolderAction, tx: &mut Tx) {
        if !self.folder_actions().any(|available| available == action) {
            return;
        }
        let workspace = match action {
            FolderAction::AddProject | FolderAction::NewWorktree => {
                self.environment().map(|env| env.id.clone())
            }
            FolderAction::NewWorkspace | FolderAction::NewWslWorkspace => None,
        };
        let project_host = self
            .environment()
            .filter(|_| action == FolderAction::AddProject)
            .map(|env| self.bridge.workspace_host(&env.id));
        let place = match (action, project_host) {
            (FolderAction::NewWslWorkspace, _) => Place::Wsl {
                distros: self.bridge.wsl_distros(),
                chosen: None,
            },
            (_, Some(Host::Wsl { distro })) => Place::Wsl {
                distros: Load::Idle,
                chosen: Some(distro.clone()),
            },
            (_, Some(host @ Host::Extension { .. })) => Place::Connected(host.clone()),
            (_, Some(Host::Local | Host::Ssh { .. }) | None) => Place::Here,
        };
        self.folder = Folder {
            workspace,
            place,
            source: self
                .group()
                .filter(|_| action == FolderAction::NewWorktree)
                .map(|g| g.root.clone()),
            ..Folder::default()
        };
        self.menu = Menu::Folder;
        tx.focus(PATH, false);
    }

    pub(in crate::shell) fn distro_of(&self, env: &Environment) -> Option<&WslDistro> {
        self.bridge.workspace_host(&env.id).distro()
    }

    pub(in crate::shell) fn machine_of(&self, env: &Environment) -> Option<&ExtensionMachine> {
        self.bridge.workspace_host(&env.id).machine()
    }

    fn browse_start(&self) -> Option<PathBuf> {
        let typed = &self.folder.path.text;
        if let Some(distro) = self.folder.distro() {
            let linux = Some(typed.as_str())
                .filter(|path| path.starts_with('/'))
                .unwrap_or(WSL_START);
            return Some(wsl_unc_path(distro.as_str(), linux));
        }
        Some(PathBuf::from(typed))
            .filter(|path| path.is_absolute())
            .or_else(|| {
                self.group()
                    .map(|g| g.root.clone())
                    .filter(|path| path.is_absolute())
            })
    }

    fn browse_folder(&mut self, tx: &mut Tx) {
        if self.folder.source.is_some() || self.menu != Menu::Folder || !self.can_open_folder() {
            return;
        }
        let owner = Arc::clone(&self.folder.owner);
        let options = rune::FileDialogOptions {
            title: if self.folder.workspace.is_some() {
                ADD
            } else {
                NEW
            }
            .to_owned(),
            directory: self.browse_start(),
            ..rune::FileDialogOptions::default()
        };
        tx.open_folder(options, move |s: &mut State, result, tx| {
            let m = &mut s.home;
            if m.menu != Menu::Folder
                || !Arc::ptr_eq(&owner, &m.folder.owner)
                || !m.can_open_folder()
            {
                return;
            }
            match result {
                Ok(Some(path)) => match m.folder.picked(path) {
                    Ok(path) => {
                        m.folder.path.replace_text(path);
                        m.folder.result = Load::Idle;
                    }
                    Err(problem) => m.folder.result = Load::Failed(problem),
                },
                Ok(None) => {}
                Err(error) => {
                    m.folder.result = Load::Failed(format!("Could not choose a folder: {error}"));
                }
            }
            tx.focus(PATH, false);
        });
    }

    fn submit_folder(&mut self) {
        if !self.can_open_folder() || self.menu != Menu::Folder {
            return;
        }
        if let Some(root) = &self.folder.source {
            let Some((env, group)) = self.local_project() else {
                return;
            };
            if group.root != *root || self.folder.workspace.as_ref() != Some(&env.id) {
                self.folder.result =
                    Load::Failed("The selected project changed. Start again.".into());
                return;
            }
            self.folder.result = self.bridge.new_worktree(
                env.id.clone(),
                root.clone(),
                self.folder.path.text.trim(),
            );
            return;
        }
        if self.folder.is_wsl() {
            self.submit_wsl_folder();
            return;
        }
        if let Place::Connected(host) = &self.folder.place {
            let Some(workspace) = self.folder.workspace.clone() else {
                return;
            };
            self.folder.result = self.bridge.open_machine_folder(
                workspace,
                host.clone(),
                self.folder.path.text.trim().to_owned(),
            );
            return;
        }
        self.folder.result = self.bridge.open_folder(
            self.folder.workspace.clone(),
            PathBuf::from(&self.folder.path.text),
        );
    }

    fn submit_wsl_folder(&mut self) {
        let typed = self.folder.path.text.trim();
        let inside = parse_wsl_path(&PathBuf::from(typed));
        let chosen = self.folder.distro().cloned();
        self.folder.result = match (chosen, inside) {
            (None, _) => Load::Failed(CHOOSE_DISTRO.into()),
            (Some(distro), Some(path)) if !path.distro.eq_ignore_ascii_case(distro.as_str()) => {
                Load::Failed(OTHER_DISTRO.into())
            }
            (Some(distro), inside) => {
                let path = inside.map_or_else(|| typed.to_owned(), |path| path.linux);
                self.bridge
                    .open_wsl_folder(self.folder.workspace.clone(), distro, path)
            }
        };
    }

    pub(in crate::shell) fn poll_folder(&mut self, tx: &mut Tx) -> bool {
        let listed = self.folder.poll_distros(tx) | self.poll_machines(tx);
        if !self.folder.result.poll(tx) {
            return listed;
        }
        if matches!(self.folder.result, Load::Failed(_)) {
            self.menu = Menu::Folder;
            return true;
        }
        let Load::Ready((mut opened, root)) = std::mem::take(&mut self.folder.result) else {
            return false;
        };
        let Load::Ready(profile) = &mut self.profile else {
            return true;
        };
        let Some(group) = opened.groups.iter().position(|g| g.root == root) else {
            return true;
        };
        let workspace = if let Some(index) = profile
            .environments
            .iter()
            .position(|env| env.id == opened.id)
        {
            let existing = &mut profile.environments[index];
            for g in &mut opened.groups {
                if let Some(previous) = existing.groups.iter_mut().find(|old| old.root == g.root) {
                    std::mem::swap(g, previous);
                }
            }
            *existing = opened;
            index
        } else {
            profile.environments.push(opened);
            profile.environments.len() - 1
        };
        let worktree = self.folder.source.is_some();
        self.folder = Folder::default();
        if self.menu == Menu::Folder {
            self.navigate(Page::Session);
            self.select_environment(workspace);
            self.select_group(group);
            if worktree {
                self.new_chat(tx);
            }
        }
        true
    }
}

pub(in crate::shell) fn action(name: &'static str) -> El {
    row()
        .key(name)
        .role("button")
        .label(name)
        .focusable(true)
        .h(32.)
        .px(10.)
        .items_center()
        .radius(6.)
        .hover_fill(crate::ui::theme::color(SELECTED))
        .child(ui::label(name, INK))
}

fn choice(key: String, name: &str, is_chosen: bool) -> El {
    let option = row()
        .key(key)
        .role("radio")
        .label(name.to_owned())
        .focusable(true)
        .press_on_return()
        .h(32.)
        .px(10.)
        .items_center()
        .radius(6.)
        .checked(is_chosen)
        .hover_fill(crate::ui::theme::color(SELECTED))
        .child(super::super::content::caption(
            name,
            if is_chosen { INK } else { MUTED },
        ));
    if is_chosen {
        option.fill(crate::ui::theme::color(SELECTED))
    } else {
        option
    }
}

fn distro_picker(folder: &Folder) -> Option<El> {
    let Place::Wsl { distros, chosen } = &folder.place else {
        return None;
    };
    let hint = |text: &str| super::super::content::caption(text, MUTED).key("wsl-distros");
    let found = match distros {
        Load::Idle => return chosen.as_ref().map(|distro| hint(&distro.to_string())),
        Load::Pending(_) => return Some(hint("Looking for WSL distributions…")),
        Load::Failed(problem) => return Some(hint(problem)),
        Load::Ready(found) if found.is_empty() => return Some(hint(NO_DISTROS)),
        Load::Ready(found) => found,
    };
    let mut picker = col()
        .key("wsl-distros")
        .role("radiogroup")
        .label("WSL distribution")
        .gap(4.);
    for distro in found {
        let distribution = distro.clone();
        let option = choice(
            format!("wsl-distro-{distro}"),
            distro.as_str(),
            chosen.as_ref() == Some(distro),
        );
        picker = picker.child(option.on_press(move |s: &mut State| {
            let folder = &mut s.home.folder;
            if folder.pending() {
                return;
            }
            if let Place::Wsl { chosen, .. } = &mut folder.place {
                *chosen = Some(distribution.clone());
                folder.result = Load::Idle;
            }
        }));
    }
    Some(picker)
}

fn folder_error(message: &str, worktree: bool) -> String {
    if worktree {
        if let Some(branch) = message.lines().find_map(|line| {
            line.split_once("fatal: a branch named '")?
                .1
                .strip_suffix("' already exists")
        }) {
            return format!("Branch ‘{branch}’ already exists. Choose a different worktree name.");
        }
    }
    message.to_owned()
}

struct Wording {
    title: &'static str,
    label: &'static str,
    placeholder: &'static str,
}

fn wording(folder: &Folder) -> Wording {
    if folder.source.is_some() {
        return Wording {
            title: CREATE,
            label: BRANCH,
            placeholder: "feature-name",
        };
    }
    let (new, label, placeholder) = match folder.place {
        Place::Here | Place::Machine(_) => (NEW, "Local project folder", "Absolute path"),
        Place::Wsl { .. } => (
            NEW_WSL,
            "Project folder in WSL",
            "/home/you/project or ~/project",
        ),
        Place::Connected(_) => (NEW, "Project folder in the machine", "/home/you/project"),
    };
    let title = if folder.workspace.is_some() { ADD } else { new };
    Wording {
        title,
        label,
        placeholder,
    }
}

pub(in crate::shell) fn form(m: &Model) -> El {
    if let Place::Machine(machines) = &m.folder.place {
        return machines::form(machines);
    }
    let pending = m.folder.pending();
    let worktree = m.folder.source.is_some();
    let Wording {
        title,
        label,
        placeholder,
    } = wording(&m.folder);
    let can_browse = !worktree && (m.folder.is_local() || m.folder.is_wsl());
    let mut body = col()
        .key("folder-form")
        .gap(10.)
        .padding(8.)
        .child(ui::label(title, INK))
        .children(distro_picker(&m.folder))
        .child(
            row()
                .center_y()
                .child(ui::label(label, MUTED))
                .child(rune::spacer())
                .children((can_browse && m.can_open_folder()).then(|| {
                    action(BROWSE).on_press(|s: &mut State, tx: &mut Tx| s.home.browse_folder(tx))
                })),
        )
        .child(
            text_input(&m.folder.path, TextStyle::new(14., 400.))
                .key(PATH)
                .label(label)
                .single_line()
                .read_only(pending)
                .h(36.)
                .pt(8.)
                .px(8.)
                .radius(6.)
                .fill(crate::ui::theme::color(ui::BACKDROP))
                .color(crate::ui::theme::color(INK))
                .placeholder(placeholder, crate::ui::theme::color(MUTED))
                .on_edit(|s: &mut State| &mut s.home.folder.path)
                .on_input_key(|s: &mut State, event, _| {
                    if event.key != Key::Enter {
                        return false;
                    }
                    s.home.submit_folder();
                    true
                }),
        );
    if let Some(root) = &m.folder.source {
        body = body.child(
            super::super::content::caption(
                &format!("From {} · Uses Git worktree settings", root.display()),
                MUTED,
            )
            .wrap_anywhere(),
        );
    }
    if let Load::Failed(error) = &m.folder.result {
        body = body.child(
            super::super::content::caption(&folder_error(error, worktree), MUTED)
                .key("folder-error")
                .role("alert")
                .wrap_anywhere(),
        );
    }
    if pending {
        return body.child(ui::label("Opening…", MUTED).key("folder-pending"));
    }
    body.child(
        row()
            .key("folder-actions")
            .gap(6.)
            .child(rune::spacer())
            .child(action("Cancel").on_press(|s: &mut State| s.home.menu = Menu::Closed))
            .child(
                action(if worktree { CREATE } else { "Open folder" })
                    .fill(crate::ui::theme::color(SELECTED))
                    .on_press(|s: &mut State| s.home.submit_folder()),
            ),
    )
}

#[cfg(test)]
#[path = "../../../tests/flows/shell_workspace/suite.rs"]
pub(in crate::shell) mod tests;
