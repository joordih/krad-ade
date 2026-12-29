use super::{Created, Destination, Load, Model, Page, Terminal};
use crate::features::{editor::UtilityTab, session::terminal::Profile};
use krad_domain::NodeKind;
use rune::Tx;

impl Model {
    pub(in crate::shell) fn ensure_editor_terminal(&mut self, tx: &mut Tx) -> bool {
        if self.page != Page::Editor || !self.editor.shows_utility(UtilityTab::Terminal) {
            self.creation.viewed_terminal = None;
            return false;
        }
        if !self.can_create_chat() || self.bridge.read_only() || self.creation.pending() {
            return false;
        }
        let Some(group) = self.group() else {
            return false;
        };
        let empty = group.sessions.is_empty();
        let mut changed = false;
        if self.selected().is_none() && !empty {
            let Some(index) = group.sessions.iter().position(|session| {
                session.id.is_some()
                    && session.placement.is_none()
                    && !session.panes.iter().any(|p| p.cloud)
            }) else {
                return false;
            };
            self.pin_session(index);
            changed = true;
        }
        let id = self.shell_session().and_then(|s| s.id);
        if self
            .creation
            .viewed_terminal
            .as_ref()
            .is_some_and(|((env, root), saved)| {
                *saved == id
                    && self.environment().is_some_and(|e| e.id == *env)
                    && self.group().is_some_and(|g| g.root == *root)
            })
        {
            return changed;
        }
        self.creation.viewed_terminal = self.target().map(|project| (project, id));
        if self.creation.terminal.opening.is_some() {
            return changed;
        }
        let on_remote = self.environment().is_some_and(|env| {
            self.distro_of(env).is_some() || (self.machine_of(env).is_some() && self.ssh_ready(env))
        });
        if empty && (self.can_create() || on_remote) {
            self.first_editor_terminal();
        } else if self.can_open_editor_terminal() {
            self.open_editor_terminal(tx);
        } else {
            return changed;
        }
        self.creation.terminal.automatic = true;
        true
    }

    fn first_editor_terminal(&mut self) {
        let Some((environment, root)) = self.target() else {
            return;
        };
        self.creation.terminal = Terminal {
            request: self.bridge.create_terminal(environment, root),
            context: Some(Destination::Panel(Page::Editor)),
            ..Terminal::default()
        };
    }

    pub(super) fn place_first_terminal(&mut self, created: &Created, tx: &mut Tx) {
        let Load::Ready(profile) = &mut self.profile else {
            return;
        };
        let Some(env) = profile
            .environments
            .iter_mut()
            .find(|e| e.matches_workspace(&created.data))
        else {
            return;
        };
        let Some((group, index)) =
            env.insert_session(&created.data, created.id, NodeKind::Terminal)
        else {
            self.creation.terminal.request =
                Load::Failed("Reload the project to see its terminal.".into());
            return;
        };
        let project = (env.id.clone(), env.groups[group].root.clone());
        let session = env.groups[group].sessions[index].clone();
        let Some(id) = session.id else { return };
        self.creation.temporary.push((project.clone(), session));
        if self.page == Page::Editor
            && self.target().as_ref() == Some(&project)
            && self.selected().is_none()
        {
            self.pin_session(index);
            self.creation.terminal.target = Some((project, id));
            self.queue_shell(created.id, tx);
        }
    }

    pub(in crate::shell) fn split_editor_terminal(&mut self, tx: &mut Tx) {
        if self.page != Page::Editor || !self.can_open_editor_terminal() {
            return;
        }
        let Some(anchor) = self.visible_shell(false) else {
            return;
        };
        self.new_editor_terminal(tx);
        self.creation.terminal.context = Some(Destination::EditorSplit(anchor));
    }

    pub(in crate::shell) fn editor_profile(&mut self, profile: Profile, tx: &mut Tx) {
        if !self.can_create() || !self.can_open_editor_terminal() || self.page != Page::Editor {
            return;
        }
        self.new_editor_terminal(tx);
        self.creation.terminal.profile = Some(profile);
    }

    pub(in crate::shell) fn editor_terminal_error(&self) -> Option<&str> {
        let job = &self.creation.terminal;
        if matches!(job.context, Some(Destination::Panel(Page::Editor))) {
            if let Load::Failed(error) = &job.request {
                return Some(error);
            }
        }
        None
    }
}
