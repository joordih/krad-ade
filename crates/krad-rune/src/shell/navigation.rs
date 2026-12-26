use super::{Model, Page};
use crate::runtime::bridge::files::Project;
use crate::{features::palette, State};
use krad_domain::{NavigationStep, SessionId, TerminalId};
use rune::{Chord, ChordKey, ChordMod, KeyEvent, KeyPlatform, Tx};
use std::collections::{HashMap, HashSet};

pub(super) fn shortcut(event: &KeyEvent, tx: &Tx) -> Option<NavigationStep> {
    let (back, forward) = if tx.key_platform() == KeyPlatform::Mac {
        let back = Chord::new(ChordKey::Char('-')).with(ChordMod::Ctrl);
        (back, back.with(ChordMod::Shift))
    } else {
        (
            Chord::new(ChordKey::Left).with(ChordMod::Alt),
            Chord::new(ChordKey::Right).with(ChordMod::Alt),
        )
    };
    if forward.matches_tx(event, tx) {
        Some(NavigationStep::Forward)
    } else if back.matches_tx(event, tx) {
        Some(NavigationStep::Back)
    } else {
        None
    }
}

pub(super) fn go(s: &mut State, step: NavigationStep, tx: &mut Tx) -> bool {
    if !s.home.can_navigate(step) {
        return false;
    }
    match s.home.page {
        Page::Settings => {
            s.home.leave_settings(tx);
            true
        }
        Page::Notes => {
            crate::features::notes::sync_editing(s);
            if let Some(notes) = s.home.notes_mut() {
                notes.navigate_history(step, tx);
            }
            true
        }
        Page::Editor if step == NavigationStep::Back && s.home.at_note_source() => {
            s.home.return_to_note(tx);
            true
        }
        Page::Editor => {
            s.home.editor.navigate_history(step, &s.home.drafts);
            true
        }
        _ => false,
    }
}

pub(super) type Place = (String, SessionId);

struct Tabs {
    side: crate::features::session::SidePreferences,
    editor_shell: Option<TerminalId>,
    split: Option<TerminalId>,
    active: TerminalId,
    hidden: HashSet<TerminalId>,
}

struct Origin {
    page: Page,
    session: Option<(usize, Option<SessionId>)>,
}

#[derive(Default)]
pub(super) struct Navigation {
    open: Vec<Place>,
    tabs: HashMap<Place, Tabs>,
    files: HashMap<Project, crate::features::editor::OpenFiles>,
    settings: Option<Origin>,
    settings_focus: Option<String>,
    companions: Option<Origin>,
    source: Option<(std::path::PathBuf, usize)>,
}

impl Model {
    pub(crate) fn open_note_source(
        &mut self,
        index: usize,
        path: &std::path::Path,
        line: Option<usize>,
    ) {
        if self.page != Page::Notes
            || !self
                .notes()
                .is_some_and(crate::features::notes::Model::has_note)
        {
            return;
        }
        let Some(Project { root, .. }) = self.editor_project() else {
            return;
        };
        self.navigate(Page::Editor);
        self.navigation.source = Some((path.to_owned(), index));
        self.editor
            .open_project_line(&root, path.to_owned(), line, &self.drafts);
    }

    pub(super) fn at_note_source(&self) -> bool {
        self.navigation
            .source
            .as_ref()
            .is_some_and(|(path, _)| self.editor.selected_path() == Some(path.as_path()))
    }

    pub(super) fn return_to_note(&mut self, tx: &mut Tx) {
        let Some((_, index)) = self.navigation.source.take() else {
            return;
        };
        self.navigate(Page::Notes);
        if let Some(notes) = self.notes() {
            notes.reveal_source(index, tx);
        }
    }

    fn can_navigate(&self, step: NavigationStep) -> bool {
        match self.page {
            Page::Settings => step == NavigationStep::Back && self.navigation.settings.is_some(),
            Page::Notes => self.notes().is_some_and(|notes| notes.can_navigate(step)),
            Page::Editor => {
                (step == NavigationStep::Back && self.at_note_source())
                    || self.editor.can_navigate(step)
            }
            _ => false,
        }
    }

    pub(super) fn history_controls(&self, menu: &mut palette::Model, mac: bool) {
        for (step, label, hint) in [
            (
                NavigationStep::Back,
                "Navigate back",
                if mac { "⌃−" } else { "Alt+←" },
            ),
            (
                NavigationStep::Forward,
                "Navigate forward",
                if mac { "⌃⇧−" } else { "Alt+→" },
            ),
        ] {
            if self.can_navigate(step) {
                let context = match self.page {
                    Page::Settings => "Return from Settings",
                    Page::Notes => "Note history",
                    Page::Editor if step == NavigationStep::Back && self.at_note_source() => {
                        "Back to note"
                    }
                    _ => "Editor history",
                };
                menu.add_control(label, context, hint, palette::Outcome::History(step));
            }
        }
    }

    pub(super) fn open_sessions(&self) -> &[Place] {
        &self.navigation.open
    }

    pub(super) fn hidden_tabs(&self, place: &Place) -> Option<&HashSet<TerminalId>> {
        self.navigation.tabs.get(place).map(|tabs| &tabs.hidden)
    }

    pub(super) fn hide_saved_tab(
        &mut self,
        place: &Place,
        id: TerminalId,
        left: Option<TerminalId>,
    ) {
        if let Some(tabs) = self.navigation.tabs.get_mut(place) {
            tabs.hidden.insert(id);
            if let Some(left) = left.filter(|_| tabs.active == id) {
                tabs.active = left;
            }
        }
    }

    pub(super) fn show_saved_tabs(&mut self, place: &Place, shown: &[TerminalId]) {
        if let Some(tabs) = self.navigation.tabs.get_mut(place) {
            tabs.hidden.retain(|id| !shown.contains(id));
        }
        if !self.navigation.open.contains(place) {
            self.navigation.open.push(place.clone());
        }
    }

    pub(super) fn keep_session_open(&mut self, index: usize) {
        if let Some(place) = self.place(index) {
            if !self.navigation.open.contains(&place) {
                self.navigation.open.push(place);
            }
        }
    }

    pub(super) fn drop_open_session(&mut self, place: &Place) {
        self.navigation.open.retain(|open| open != place);
    }

    fn place(&self, index: usize) -> Option<Place> {
        let session = self.group()?.sessions.get(index)?;
        Some((self.environment()?.id.clone(), session.id?))
    }

    pub(super) fn remember_tabs(&mut self) {
        let Some(index) = self.session else { return };
        let Some(place) = self.place(index) else {
            return;
        };
        let Some(session) = self.group().and_then(|g| g.sessions.get(index)) else {
            return;
        };
        let Some(active) = self.detail.active(session) else {
            return;
        };
        let tabs = Tabs {
            side: self.detail.side_preferences(),
            editor_shell: self.detail.editor_shell,
            split: self.detail.split.pane,
            active: session.panes[active].id,
            hidden: std::mem::take(&mut self.detail.hidden),
        };
        self.navigation.tabs.insert(place, tabs);
    }

    pub(super) fn pin_session(&mut self, index: usize) {
        self.remember_tabs();
        self.detail.reset_for_session();
        self.session = Some(index);
        self.keep_session_open(index);
        let Some(place) = self.place(index) else {
            return;
        };
        let Some(mut tabs) = self.navigation.tabs.remove(&place) else {
            return;
        };
        let Some(session) = self.group().and_then(|g| g.sessions.get(index)) else {
            return;
        };
        let selected = session
            .panes
            .iter()
            .position(|pane| pane.id == tabs.active)
            .or_else(|| self.detail.active(session));
        if let Some(selected) = selected {
            tabs.hidden.remove(&session.panes[selected].id);
            self.detail.select_pane(selected);
        }
        self.detail.hidden = tabs.hidden;
        if self.page == Page::Editor {
            self.detail.editor_shell = tabs.editor_shell;
        }
        self.detail.split.pane = tabs.split;
        self.detail.restore_side(tabs.side);
    }

    pub(super) fn choose_view(&mut self, page: Page, tx: &mut Tx) {
        if matches!(self.page, Page::Kraddie | Page::Automations)
            && (page == self.page || page == Page::Session)
        {
            if let Some(origin) = self.navigation.companions.take() {
                if page != Page::Session || origin.page == Page::Session {
                    self.return_to(&origin);
                    if self.page == Page::NewChat {
                        tx.focus("new-chat-draft", false);
                    } else if self.chat_key().is_some() {
                        tx.focus("chat-draft", false);
                    }
                    return;
                }
            }
            self.navigate(Page::Session);
        } else if page == Page::NewChat {
            self.new_chat(tx);
        } else {
            self.navigate(page);
        }
    }

    fn origin(&self, page: Page) -> Origin {
        Origin {
            page,
            session: self
                .selected()
                .map(|index| (index, self.place(index).map(|(_, id)| id))),
        }
    }

    pub(super) fn remember_view(&mut self, page: Page) {
        if self.page == page {
            return;
        }
        if page != Page::Settings && !(self.page == Page::Settings && page == Page::Editor) {
            self.navigation.source = None;
        }
        match page {
            Page::Kraddie | Page::Automations => match self.page {
                Page::NewChat => self.navigation.companions = Some(self.origin(Page::NewChat)),
                Page::Session | Page::Editor => {
                    self.navigation.companions = Some(self.origin(Page::Session));
                }
                _ => {}
            },
            Page::Settings => {}
            _ => self.navigation.companions = None,
        }
        self.navigation.settings_focus = None;
        self.navigation.settings = (page == Page::Settings).then(|| self.origin(self.page));
    }

    pub(super) fn open_settings(&mut self, focus: Option<String>) {
        if self.page != Page::Settings {
            self.navigate(Page::Settings);
            self.navigation.settings_focus = focus;
        }
    }

    pub(crate) fn leave_settings(&mut self, tx: &mut Tx) {
        let focus = self.navigation.settings_focus.take();
        self.back_to_sessions();
        if let Some(key) = focus {
            tx.focus(key, false);
        } else if self.page == Page::NewChat {
            tx.focus("new-chat-draft", false);
        }
    }

    pub(super) fn restore_view(&mut self) -> bool {
        let Some(origin) = self.navigation.settings.take() else {
            return false;
        };
        self.return_to(&origin);
        true
    }

    fn return_to(&mut self, origin: &Origin) {
        self.navigate(origin.page);
        if let Some((index, id)) = origin.session {
            let restored = self.group().and_then(|group| match id {
                Some(id) => group
                    .sessions
                    .iter()
                    .position(|session| session.id == Some(id)),
                None => group
                    .sessions
                    .get(index)
                    .filter(|s| s.id.is_none())
                    .map(|_| index),
            });
            if let Some(index) = restored {
                self.pin_session(index);
            }
        }
    }

    pub(super) fn restore_files(&mut self) {
        if self.page != Page::Editor {
            return;
        }
        let Some(project) = self.editor_project() else {
            return;
        };
        let remote = self
            .remote_files
            .ready()
            .filter(|(p, _)| **p == project)
            .map(|(_, link)| link);
        self.editor.set_remote(remote);
        if self.editor.project_root().as_os_str().is_empty() {
            if let Some(files) = self.navigation.files.remove(&project) {
                self.editor.restore_files(&project.root, files);
            }
        }
    }

    pub(super) fn park_remote_editor(&mut self) {
        if let Some((project, _)) = self.remote_files.ready() {
            if self.editor.is_remote() {
                let editor = std::mem::take(&mut self.editor);
                if let Some(files) = editor.into_open_files(&project.root) {
                    self.navigation.files.insert(project.clone(), files);
                }
            }
        }
    }

    pub(super) fn forget_session_navigation(&mut self, env: &str, session: SessionId) {
        let place = (env.to_owned(), session);
        self.navigation.tabs.remove(&place);
        self.drop_open_session(&place);
    }

    pub(super) fn forget_project_navigation(&mut self, workspace: &str, root: &std::path::Path) {
        self.navigation
            .files
            .retain(|project, _| project.environment != workspace || project.root != root);
    }

    pub(super) fn forget_workspace_navigation(&mut self, id: &str) {
        self.navigation
            .files
            .retain(|project, _| project.environment != id);
        self.navigation.tabs.retain(|(env, _), _| env != id);
        self.navigation.open.retain(|(env, _)| env != id);
    }

    pub(super) fn leave_project(&mut self) {
        let editor = std::mem::take(&mut self.editor);
        if let Some(project) = self.editor_project() {
            if let Some(files) = editor.into_open_files(&project.root) {
                self.navigation.files.insert(project, files);
            }
        }
        self.remember_tabs();
        self.session = None;
        self.navigation.settings = None;
        self.navigation.settings_focus = None;
        self.navigation.companions = None;
        self.navigation.source = None;
    }
}

#[cfg(test)]
#[path = "../../tests/flows/shell_navigation.rs"]
mod tests;
