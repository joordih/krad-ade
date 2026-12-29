use super::{workspace::action, Model};
use crate::{
    runtime::profile::Environment,
    ui::{MUTED, SURFACE},
    Page, State,
};
use krad_domain::Host;
use krad_protocol::HostState;
use rune::{row, El};

const CONNECT: &str = "Connect via SSH";
const RETRY_FILES: &str = "Retry file access";
const RETRY: &str = "Reconnect via SSH";
const CONNECT_WSL: &str = "Connect to WSL";
const RETRY_WSL: &str = "Reconnect to WSL";
const CONNECT_MACHINE: &str = "Connect";
const RETRY_MACHINE: &str = "Reconnect";

pub(super) const fn connect_hint(host: &Host) -> &'static str {
    match host {
        Host::Wsl { .. } => "Connect to WSL to send a message.",
        Host::Extension { .. } => "Connect to the workspace to send a message.",
        Host::Local | Host::Ssh { .. } => "Connect via SSH to send a message.",
    }
}

impl Model {
    pub(super) fn ssh_ready(&self, env: &Environment) -> bool {
        self.bridge
            .ssh_state(env)
            .is_some_and(HostState::is_connected)
    }

    pub(super) fn connect_shown_remote(&mut self) {
        let Some(env) = self.environment() else {
            return;
        };
        let host = self.bridge.workspace_host(&env.id);
        let connects = host.distro().is_some() || host.machine().is_some();
        if self.shown_remote.as_ref() == Some(&env.id) || !connects {
            return;
        }
        let Some(state) = self.bridge.ssh_state(env) else {
            return;
        };
        if *state == HostState::NotShown {
            self.bridge.connect_ssh(env);
        }
        self.shown_remote = Some(env.id.clone());
    }

    pub(super) fn ssh_banner(&self, env: &Environment) -> Option<El> {
        if !matches!(
            self.page,
            Page::Session | Page::NewChat | Page::Notes | Page::Editor
        ) {
            return None;
        }
        let state = self.bridge.ssh_state(env)?;
        let (connect, retry) = match self.bridge.workspace_host(&env.id) {
            Host::Wsl { .. } => (CONNECT_WSL, RETRY_WSL),
            Host::Extension { .. } => (CONNECT_MACHINE, RETRY_MACHINE),
            Host::Local | Host::Ssh { .. } => (CONNECT, RETRY),
        };
        let (message, button) = match state {
            HostState::Connected { .. } => {
                let Load::Failed(message) = &self.remote_files.access else {
                    return None;
                };
                if !self.needs_remote_files() || self.remote_files.project != self.remote_project()
                {
                    return None;
                }
                (message.as_str(), Some(RETRY_FILES))
            }
            HostState::NotShown if self.page == Page::Editor => {
                ("Connect to open project files", Some(connect))
            }
            HostState::NotShown if self.page == Page::Notes => {
                ("Connect to open project notes", Some(connect))
            }
            HostState::NotShown => ("Connect to use chats", Some(connect)),
            HostState::Failed { reason } => (reason.as_str(), Some(retry)),
            HostState::Disconnected => ("Disconnected", Some(retry)),
            HostState::SigningIn { .. } => ("Signing in…", None),
            HostState::Reconnecting { .. } => ("Reconnecting…", None),
            HostState::Connecting | HostState::SignedIn => ("Connecting…", None),
        };
        let title = format!("{} · {message}", env.host);
        let mut bar = row()
            .key("session-ssh")
            .center_y()
            .gap(8.)
            .px(10.)
            .h(42.)
            .radius(10.)
            .fill(crate::ui::theme::color(SURFACE))
            .child(
                super::content::caption(&title, MUTED)
                    .help(title)
                    .grow(1.)
                    .min_w(0.)
                    .shrink()
                    .truncate(),
            );
        if let Some(name) = button {
            let id = env.id.clone();
            let destination = env.host.clone();
            bar = bar.child(
                action(name)
                    .press_on_return()
                    .on_press(move |s: &mut State| {
                        let home = &s.home;
                        if let Some(current) = home
                            .environment()
                            .filter(|e| e.id == id && e.host == destination)
                        {
                            if name == RETRY_FILES {
                                if matches!(home.remote_files.access, Load::Failed(_))
                                    && home.remote_project() == home.remote_files.project
                                {
                                    s.home.remote_files = Files::default();
                                    s.home.reset_notes();
                                }
                            } else {
                                home.bridge.connect_ssh(current);
                            }
                        }
                    }),
            );
        }
        Some(bar)
    }
}

use super::Load;
use crate::runtime::bridge::files::Project;
use krad_host::HostLink;

#[derive(Default)]
pub(super) struct Files {
    project: Option<Project>,
    access: Load<HostLink>,
    find: bool,
}

impl Files {
    pub(super) fn ready(&self) -> Option<(&Project, &HostLink)> {
        let Load::Ready(link) = &self.access else {
            return None;
        };
        Some((self.project.as_ref()?, link))
    }
}

impl Model {
    pub(super) fn editor_project(&self) -> Option<Project> {
        if let Some((env, group)) = self.local_project() {
            return Some(Project {
                environment: env.id.clone(),
                host: krad_domain::Host::Local,
                root: group.root.clone(),
            });
        }
        let (project, _) = self.remote_files.ready()?;
        self.remote_project().filter(|current| current == project)
    }
    pub(crate) fn remote_editor_status(&self) -> &str {
        match &self.remote_files.access {
            Load::Failed(message) => message,
            Load::Pending(_) => "Opening remote project…",
            _ => "Remote files require a runtime connection",
        }
    }

    fn remote_project(&self) -> Option<Project> {
        let env = self.environment().filter(|env| self.ssh_ready(env))?;
        let root = &self.group()?.root;
        krad_domain::is_rooted(root).then(|| Project {
            environment: env.id.clone(),
            host: self.bridge.workspace_host(&env.id).clone(),
            root: root.clone(),
        })
    }

    pub(super) fn can_find_files(&self) -> bool {
        self.local_project().is_some() || self.remote_project().is_some()
    }

    pub(super) fn open_file_search(&mut self, tx: &mut rune::Tx) {
        if self.local_project().is_some() {
            self.editor.find_in_files(tx);
        } else {
            self.poll_remote_files(tx, true);
            self.remote_files.find = true;
            self.resume_find(tx);
        }
    }

    fn resume_find(&mut self, tx: &mut rune::Tx) -> bool {
        if self.page != Page::Editor || matches!(self.remote_files.access, Load::Failed(_)) {
            self.remote_files.find = false;
        }
        if !self.remote_files.find || self.remote_files.ready().is_none() {
            return false;
        }
        self.remote_files.find = false;
        self.restore_files();
        self.editor.find_in_files(tx);
        true
    }

    pub(crate) fn project_files(&self) -> Option<(Project, HostLink)> {
        let project = self.editor_project()?;
        let link = if project.host.is_local() {
            HostLink::Local
        } else {
            self.remote_files.ready()?.1.clone()
        };
        (link.is_ready() && link.host() == project.host).then_some((project, link))
    }

    fn viewing_changes(&self) -> bool {
        self.page == Page::Session && self.changes_views > 0 && self.detail.changes_open()
    }

    pub(super) fn changes_access(&self) -> Option<Result<HostLink, String>> {
        if !self.viewing_changes() {
            return None;
        }
        if !self
            .group()
            .zip(self.tab_session())
            .is_some_and(|(group, session)| {
                crate::features::session::supports_changes(group, session)
            })
        {
            return Some(Err("Project changes unavailable for this session".into()));
        }
        if self.bridge.read_only() {
            return Some(Err("Read only · Saved comments".into()));
        }
        if !self.bridge.connected() {
            return None;
        }
        let env = self.environment()?;
        if env.local {
            return Some(Ok(HostLink::Local));
        }
        if !self.ssh_ready(env) {
            return Some(Err("Connect to the workspace to view changes".into()));
        }
        if let Load::Failed(message) = &self.remote_files.access {
            return Some(Err(message.clone()));
        }
        self.project_files().map(|(_, link)| Ok(link))
    }

    fn viewing_file(&self) -> bool {
        self.chat_covers == 0
            && self.tab_session().is_some_and(|session| {
                self.detail
                    .active(session)
                    .and_then(|i| session.panes.get(i))
                    .is_some_and(|pane| pane.file.is_some())
            })
    }

    fn needs_remote_files(&self) -> bool {
        matches!(self.page, Page::Notes | Page::Editor)
            || (self.viewing_changes() && self.can_review_changes())
            || self.viewing_file()
            || self.browsing_files()
    }

    pub(super) fn poll_remote_files(&mut self, tx: &mut rune::Tx, searching: bool) -> bool {
        let visible = searching || self.needs_remote_files();
        if !visible && self.remote_files.project.is_none() {
            return false;
        }
        let project = self.remote_project();
        let mut changed = false;
        if self.remote_files.project.is_some() && self.remote_files.project != project {
            self.park_remote_editor();
            self.detail.clear_changes();
            self.session_file = crate::features::editor::session_file::Preview::default();
            self.remote_files = Files::default();
            self.reset_notes();
            changed = true;
        }
        let Some(project) = project.filter(|_| visible) else {
            return changed;
        };
        if self.remote_files.project.is_none() {
            self.remote_files = Files {
                access: self.bridge.remote_files(project.clone()),
                project: Some(project.clone()),
                ..Files::default()
            };
        }
        changed |= self.remote_files.access.poll(tx);
        changed |= self.resume_find(tx);
        if self.page == Page::Notes && matches!(self.notes, Load::Idle) {
            match &self.remote_files.access {
                Load::Ready(link) => {
                    let link = link.clone();
                    let visible = std::sync::Arc::downgrade(&self.notes_owner);
                    self.notes.start(move || {
                        crate::features::notes::load_remote(&link, &project.root, &visible)
                    });
                }
                Load::Failed(message) => {
                    self.notes = Load::Failed(message.clone());
                    changed = true;
                }
                _ => {}
            }
        }
        changed
    }
}
