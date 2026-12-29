mod editor;
mod panel;
use super::{Created, Load, Model, Page, Project, Session};
use crate::features::session::{in_side_panel, terminal::Offer};
use krad_domain::{SessionId, TerminalId};
use rune::Tx;

#[derive(Default)]
pub(super) struct Terminal {
    target: Option<(Project, SessionId)>,
    pub(super) request: Load<Created>,
    context: Option<Destination>,
    opening: Option<(Page, TerminalId)>,
    profile: Option<crate::features::session::terminal::Profile>,
    automatic: bool,
}

#[derive(Clone, Copy)]
enum Destination {
    Panel(Page),
    EditorSplit(TerminalId),
    Split(TerminalId, TerminalId),
    Wsl(TerminalId),
}

impl Model {
    pub(in crate::shell) fn shell_session(&self) -> Option<&Session> {
        if !matches!(self.page, Page::Editor | Page::Session)
            || !self.can_create_chat()
            || self.bridge.read_only()
        {
            return None;
        }
        self.group()?
            .sessions
            .get(self.selected()?)
            .filter(|s| s.placement.is_none())
    }

    pub(crate) fn can_open_editor_terminal(&self) -> bool {
        let Some(session) = self.shell_session() else {
            return false;
        };
        if self.detail.shell(session).is_some() {
            return !self.creation.pending()
                && session.id.is_some()
                && !session.panes.iter().any(|pane| pane.cloud);
        }
        matches!(
            self.terminal_offer(session),
            Some(Offer::Ready | Offer::Failed(_))
        )
    }

    pub(crate) fn new_editor_terminal(&mut self, tx: &mut Tx) {
        if self.page != Page::Editor || !self.can_open_editor_terminal() {
            return;
        }
        let Some(session) = self.shell_session() else {
            return;
        };
        let Some(index) = self.detail.shell(session) else {
            return self.open_editor_terminal(tx);
        };
        let anchor = session.panes[index].id;

        if let (Some(id), Some(project)) = (session.id, self.target()) {
            self.create_panel_terminal(project, id, Some(anchor));
            tx.request_poll();
        }
    }

    pub(crate) fn open_editor_terminal(&mut self, tx: &mut Tx) {
        let Some(session) = self.shell_session() else {
            return;
        };
        if matches!(self.creation.terminal.request, Load::Pending(_)) {
            return;
        }
        if let Some(index) = self.detail.shell(session) {
            let id = session.panes[index].id;
            let Some(saved) = session.id else { return };
            self.creation.terminal.profile = None;
            self.creation.terminal.automatic = false;
            self.creation.terminal.target = self.target().map(|project| (project, saved));
            self.queue_shell(id, tx);
        } else {
            self.add_terminal();
            tx.request_poll();
        }
    }

    fn queue_shell(&mut self, id: TerminalId, tx: &mut Tx) {
        self.creation.terminal.opening = Some((self.page, id));
        tx.request_poll();
    }

    pub(in crate::shell) fn poll_panel_shell(&mut self, tx: &mut Tx) -> bool {
        let Some((page, id)) = self.creation.terminal.opening.take() else {
            return false;
        };
        let Some(session) = self.shell_session() else {
            return false;
        };
        let visible = match self.page {
            Page::Editor => self
                .editor
                .shows_utility(crate::features::editor::UtilityTab::Terminal),
            Page::Session => self
                .detail
                .showing_terminal(self.session_room(self.window_width)),
            _ => false,
        };
        if self.page != page
            || !visible
            || self
                .detail
                .shell(session)
                .is_none_or(|i| session.panes[i].id != id)
            || !self
                .creation
                .terminal
                .target
                .as_ref()
                .is_some_and(|(project, saved)| {
                    Some(*saved) == session.id && Some(project) == self.target().as_ref()
                })
        {
            return false;
        }
        let job = &self.creation.terminal;
        if self
            .detail
            .terminal
            .open_when_ready(id, job.profile, !job.automatic, tx)
        {
            return true;
        }
        self.creation.terminal.opening = Some((self.page, id));
        false
    }

    pub(in crate::shell) fn terminal_offer(&self, session: &Session) -> Option<Offer<'_>> {
        let id = session.id?;
        if !matches!(self.page, Page::Session | Page::Editor)
            || !(self.can_create() || (self.can_create_chat()))
            || session.placement.is_some()
            || self.bridge.read_only()
            || self.detail.shell(session).is_some()
            || session.panes.iter().any(|pane| pane.cloud)
        {
            return None;
        }
        let terminal = &self.creation.terminal;
        let same = terminal.target.as_ref().is_some_and(|(project, saved)| {
            *saved == id && self.target().as_ref() == Some(project)
        });
        match &terminal.request {
            Load::Pending(_) if same => Some(Offer::Pending),
            Load::Pending(_) => None,
            Load::Failed(message) if same => Some(Offer::Failed(message)),
            _ => Some(Offer::Ready),
        }
    }

    pub(in crate::shell) fn split_error(&self) -> Option<&str> {
        let job = &self.creation.terminal;
        let (project, session) = job.target.as_ref()?;
        if job.context.is_some()
            && self.target().as_ref() == Some(project)
            && self.tab_session()?.id == Some(*session)
        {
            if let Load::Failed(message) = &job.request {
                return Some(message);
            }
        }
        None
    }

    pub(crate) fn can_split(&self) -> bool {
        self.can_create_chat()
            && !self.bridge.read_only()
            && !self.creation.pending()
            && self.tab_session().is_some_and(|s| {
                s.id.is_some()
                    && s.placement.is_none()
                    && self.detail.active(s).is_some()
                    && !s.panes.iter().any(|p| p.cloud)
            })
            && self
                .group()
                .is_some_and(|group| krad_domain::parse_wsl_path(&group.root).is_none())
    }

    pub(crate) fn split_terminal(&mut self) {
        if let Some(id) = self.split_anchor(None) {
            self.split_after(id);
        }
    }

    pub(in crate::shell) fn split_after(&mut self, anchor: TerminalId) {
        if !self.can_split() {
            return;
        }
        let (Some(session), Some(project)) = (self.tab_session(), self.target()) else {
            return;
        };
        let (Some(id), Some(index)) = (session.id, self.detail.active(session)) else {
            return;
        };
        let selected = session.panes[index].id;
        if selected != anchor
            && self.visible_shell(true) != Some(anchor)
            && self.visible_shell(false) != Some(anchor)
        {
            return;
        }
        self.creation.terminal = Terminal {
            request: self.bridge.add_terminal(
                project.0.clone(),
                project.1.clone(),
                id,
                Some(anchor),
            ),
            target: Some((project, id)),
            context: Some(Destination::Split(selected, anchor)),
            ..Terminal::default()
        };
        self.detail.close_menu();
    }

    pub(in crate::shell) fn add_wsl(&mut self, anchor: TerminalId) {
        if !self.can_create() || !self.can_split() || self.split_anchor(None) != Some(anchor) {
            return;
        }
        let (Some(id), Some(project)) = (self.tab_session().and_then(|s| s.id), self.target())
        else {
            return;
        };
        self.creation.terminal = Terminal {
            request: self
                .bridge
                .add_wsl(project.0.clone(), project.1.clone(), id, anchor),
            context: Some(Destination::Wsl(anchor)),
            target: Some((project, id)),
            ..Terminal::default()
        };
        self.detail.close_menu();
    }

    pub(crate) fn add_terminal(&mut self) {
        let Some(session) = self.selected().and_then(|i| self.group()?.sessions.get(i)) else {
            return;
        };
        let (Some(Offer::Ready | Offer::Failed(_)), Some(id), Some(project)) =
            (self.terminal_offer(session), session.id, self.target())
        else {
            return;
        };
        self.create_panel_terminal(project, id, None);
    }

    fn create_panel_terminal(
        &mut self,
        project: Project,
        id: SessionId,
        anchor: Option<TerminalId>,
    ) {
        self.creation.terminal = Terminal {
            request: self
                .bridge
                .add_terminal(project.0.clone(), project.1.clone(), id, anchor),
            context: Some(Destination::Panel(self.page)),
            target: Some((project, id)),
            ..Terminal::default()
        };
    }

    pub(in crate::shell) fn poll_new_terminal(&mut self, tx: &mut Tx) -> bool {
        let request = &mut self.creation.terminal.request;
        if !request.poll(tx) {
            return false;
        }
        if matches!(request, Load::Ready(_)) {
            let Load::Ready(created) = std::mem::take(request) else {
                return true;
            };
            if created.session.is_none() {
                self.place_first_terminal(&created, tx);
            } else {
                self.place_terminal(&created, tx);
            }
        }
        true
    }

    fn place_terminal(&mut self, created: &Created, tx: &mut Tx) {
        let active = self
            .tab_session()
            .and_then(|s| s.panes.get(self.detail.active(s)?))
            .map(|p| p.id);
        let Some((project, at)) = created
            .session
            .and_then(|session| self.insert_tab(created, session))
        else {
            self.creation.terminal.request =
                Load::Failed("Terminal added. Reload the workspace to see it.".into());
            return;
        };
        let Some(destination) = self.creation.terminal.context else {
            return;
        };
        if let Destination::EditorSplit(anchor) = destination {
            if self.page == Page::Editor
                && self.target().as_ref() == Some(&project)
                && self.shell_session().and_then(|s| s.id) == created.session
                && self.visible_shell(false) == Some(anchor)
            {
                self.detail.split.editor = Some(created.id);
                self.detail.split.start = true;
                tx.request_poll();
            }
            return;
        }
        if let Destination::Panel(page) = destination {
            if page == self.page
                && self.target().as_ref() == Some(&project)
                && self.shell_session().and_then(|s| s.id) == created.session
            {
                if page == Page::Editor {
                    self.detail.end_editor_split();
                    self.detail.editor_shell = Some(created.id);
                }
                self.queue_shell(created.id, tx);
            }
            return;
        }
        if self.target().as_ref() != Some(&project)
            || self.tab_session().and_then(|s| s.id) != created.session
        {
            return;
        }
        let Some(selected) = active else {
            self.detail.select_pane(at);
            return;
        };
        if let Some(index) = self
            .tab_session()
            .and_then(|s| s.panes.iter().position(|p| p.id == selected))
        {
            self.detail.select_pane(index);
        }
        let (original, anchor) = match destination {
            Destination::Panel(_) | Destination::EditorSplit(_) => return,
            Destination::Split(original, anchor) => (original, anchor),
            Destination::Wsl(source) => {
                if selected == source {
                    self.detail.select_pane(at);
                    self.detail.terminal.focus_agent(created.id);
                    tx.request_poll();
                }
                return;
            }
        };
        if selected == original
            && (selected == anchor
                || self.visible_shell(true) == Some(anchor)
                || self.visible_shell(false) == Some(anchor))
        {
            if let Some(index) = self.tab_session().and_then(|s| {
                let at = s.panes.iter().position(|p| p.id == anchor)?;
                (!in_side_panel(s, at)).then_some(at)
            }) {
                self.detail.select_pane(index);
            }

            self.detail
                .show_split(created.id, self.session_room(self.window_width));
            tx.request_poll();
        }
    }
}
