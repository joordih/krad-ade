use super::{Menu, Model};
use crate::{
    features::editor as live_editor,
    features::palette::{self, Outcome},
    features::session as live_session,
    Page,
};
use rune::{Chord, ChordKey, ChordMod, KeyEvent, KeyPlatform, Tx};

const SLOTS: [char; 9] = ['1', '2', '3', '4', '5', '6', '7', '8', '9'];

pub(super) fn primary(c: char) -> Chord {
    Chord::new(ChordKey::Char(c)).with(ChordMod::Primary)
}

pub(super) fn palette_toggle(event: &KeyEvent, tx: &Tx) -> bool {
    let chord = if tx.key_platform() == KeyPlatform::Mac {
        primary('k')
    } else {
        primary('p').with(ChordMod::Shift)
    };
    chord.matches_tx(event, tx)
}

pub(super) fn quick_open(event: &KeyEvent, tx: &Tx) -> bool {
    let key = if tx.key_platform() == KeyPlatform::Mac {
        'o'
    } else {
        'n'
    };
    primary(key).with(ChordMod::Shift).matches_tx(event, tx)
}

pub(super) fn attention(event: &KeyEvent, tx: &Tx) -> bool {
    primary('a').with(ChordMod::Alt).matches_tx(event, tx)
}

fn slot(event: &KeyEvent, tx: &Tx) -> Option<usize> {
    let modifier = if tx.key_platform() == KeyPlatform::Mac {
        ChordMod::Primary
    } else {
        ChordMod::Alt
    };
    SLOTS.iter().position(|&digit| {
        Chord::new(ChordKey::Char(digit))
            .with(modifier)
            .matches_tx(event, tx)
    })
}

impl Model {
    pub(super) fn find_terminal(&mut self, id: krad_domain::TerminalId, tx: &mut Tx) {
        if self.visible_shell(true) == Some(id) {
            self.detail.split.terminal.find(tx);
        } else if self.visible_shell(false) == Some(id) {
            self.detail.terminal.find(tx);
        }
    }

    pub(super) fn find_in_files(&mut self, tx: &mut Tx) {
        if self.can_find_files() {
            if self.page != Page::Editor {
                self.navigate(Page::Editor);
            }
            self.open_file_search(tx);
        }
    }

    pub(super) fn palette_controls(
        &self,
        palette: &mut palette::Model,
        platform: KeyPlatform,
        focus: Option<&str>,
    ) {
        let mac = platform == KeyPlatform::Mac;
        self.history_controls(palette, mac);
        self.cloud_controls(palette);
        self.project_controls(palette, mac);
        palette.add_control(
            crate::ui::fps::TITLE,
            "Show or hide the frame rate",
            if mac {
                "⌥⇧⌘F"
            } else {
                "Ctrl+Alt+Shift+F"
            },
            Outcome::ToggleFps,
        );
        palette.add_control(
            super::usage::TITLE,
            "Cost, tokens and subscription limits",
            "",
            Outcome::ToggleUsage,
        );
        self.terminal_controls(palette, platform, focus);
        palette.add_control(
            "Toggle sidebar",
            "Projects and sessions",
            if mac { "⌃⌘S" } else { "Ctrl+Shift+B" },
            Outcome::ToggleSidebar,
        );
        if !self.bridge.inbox.items.is_empty() {
            palette.add_control(
                "Next waiting agent",
                "Open the next attention item",
                if mac { "⇧⌘J" } else { "Ctrl+Shift+J" },
                Outcome::NextAttention,
            );
        }
        self.editor_controls(palette, mac);
        if self.can_find_files() {
            palette.add_control(
                "Find in files",
                "Search project text",
                if mac { "⇧⌘F" } else { "Ctrl+Alt+F" },
                Outcome::FindInFiles,
            );
        }
        let tab = self.tab_session();
        let notes = self.page == Page::Notes
            && matches!(&self.notes, super::Load::Ready(model) if model.has_note());
        if notes || tab.is_some_and(|session| session.id.is_some()) {
            palette.add_control(
                "Toggle side panel",
                if notes {
                    "Note inspector"
                } else {
                    "Files changed and Terminal"
                },
                if mac { "⌥⌘B" } else { "Ctrl+Alt+B" },
                Outcome::ToggleSidePanel,
            );
        }
        if self.can_review_changes() {
            palette.add_control(
                live_session::REVIEW_CHANGES,
                "Files changed",
                "",
                Outcome::ReviewChanges,
            );
        }
        self.chat_controls(palette, mac, focus);
        let editor = self.page == Page::Editor && self.editor.selected_path().is_some();
        if editor || tab.is_some_and(|session| !session.panes.is_empty()) {
            let subtitle = if editor {
                "Keep unsaved drafts"
            } else {
                "Reopen from chat history"
            };
            palette.add_control(
                "Close tab",
                subtitle,
                if mac { "⌘W" } else { "Ctrl+W" },
                Outcome::CloseTab,
            );
            palette.add_control(
                "Close all tabs",
                subtitle,
                if mac { "⌥⌘W" } else { "Ctrl+Alt+Shift+W" },
                Outcome::CloseAllTabs,
            );
        }
    }

    fn chat_controls(&self, palette: &mut palette::Model, mac: bool, focus: Option<&str>) {
        if self.can_add_chat_tab() {
            palette.add_control(
                "New chat tab",
                "In this session",
                if mac {
                    "⌘T"
                } else if focus.is_some_and(|key| {
                    matches!(
                        key,
                        live_session::terminal::INPUT_KEY | live_session::terminal::split::INPUT
                    )
                }) {
                    "Ctrl+Shift+T"
                } else {
                    "Ctrl+T"
                },
                Outcome::NewChatTab,
            );
            palette.add_control(
                "Compose in Home…",
                "Choose a model and add a chat to this session",
                "",
                Outcome::ComposeTab,
            );
        }
    }
    fn editor_controls(&self, palette: &mut palette::Model, mac: bool) {
        if self.page == Page::Editor && self.editor_project().is_some() {
            palette.add_control(
                "Toggle editor panel",
                "Show or hide Terminal, Problems and Activity",
                if mac { "⇧⌘E" } else { "Ctrl+Shift+E" },
                Outcome::ToggleEditorPanel,
            );
            if self.can_choose_toolchain() {
                palette.add_control(
                    super::toolchain::SELECT,
                    "Language tools for this file",
                    "",
                    Outcome::Toolchain,
                );
            }
            if self.editor.has_viewer(&self.drafts) {
                palette.add_control(
                    "Close file viewer",
                    "Close the preview and keep pinned files",
                    "",
                    Outcome::CloseViewer,
                );
            }
            if self.can_toggle_minimap() {
                palette.add_control(
                    "Toggle minimap",
                    "Show or hide the editor minimap",
                    "",
                    Outcome::ToggleMinimap,
                );
            }
        }
    }

    pub(super) fn can_hatch(&self) -> bool {
        crate::COMPANIONS_ENABLED
            && self.bridge.connected()
            && !self.bridge.read_only()
            && self.profile_ready().is_some()
            && self.kraddies.can_hatch()
    }

    fn project_controls(&self, palette: &mut palette::Model, mac: bool) {
        if self.can_hatch() {
            palette.add_control(
                "Hatch a Kraddie…",
                "Create a companion for a project",
                "",
                Outcome::HatchKraddie,
            );
        }
        if self.editor_project().is_some() {
            palette.add_control(
                crate::features::editor::RELOAD,
                "Refresh files and Git status",
                "",
                Outcome::ReloadWorkspace,
            );
        }
        self.folder_controls(palette);
        if self.can_activate() {
            palette.add_control(
                super::activation::TITLE,
                "New terminals in this project",
                "",
                Outcome::Activation,
            );
        }
        if self.can_use_templates() {
            palette.add_control(
                super::templates::agent::TITLE,
                "Run a terminal agent in a new session",
                if mac { "⌥⌘N" } else { "Ctrl+Alt+N" },
                Outcome::Agent,
            );
            palette.add_control(
                super::templates::TEMPLATES,
                "Project templates",
                "",
                Outcome::Templates,
            );
            palette.add_control(
                super::templates::ISSUES,
                "Project issues",
                "",
                Outcome::Issues,
            );
        }
        if self.can_close_workspace() {
            palette.add_control(
                super::close_workspace::CLOSE,
                "Close the active workspace and its sessions",
                "",
                Outcome::CloseWorkspace,
            );
        }
        if self.can_remove_project() {
            palette.add_control(
                super::remove_project::REMOVE,
                "Remove the selected project from this workspace",
                "",
                Outcome::RemoveProject,
            );
        }
        if self.can_remove_worktree() {
            palette.add_control(
                super::remove_project::WORKTREE,
                "Delete the worktree folder and keep the branch",
                "",
                Outcome::RemoveWorktree,
            );
        }
        if self.can_rename_workspace() {
            palette.add_control(
                super::rename::WORKSPACE,
                "Change the current workspace name",
                "",
                Outcome::RenameWorkspace,
            );
        }
        if self.has_archive() {
            palette.add_control(
                super::archive::OPEN,
                "Archived sessions and chats",
                "",
                Outcome::Archive,
            );
        }
        if self.bridge.connected() && !self.bridge.read_only() {
            palette.add_control(
                "Toggle dark mode",
                "Switch between light and dark appearance",
                "",
                Outcome::ToggleAppearance,
            );
        }
    }

    fn view_shortcut(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if primary('n').with(ChordMod::Alt).matches_tx(event, tx) {
            if self.menu == Menu::Closed && !tx.key_repeat() {
                self.open_agent(tx);
            }
            return true;
        }

        if self.menu != Menu::Closed {
            return false;
        }
        let split = if tx.key_platform() == KeyPlatform::Mac {
            primary('d')
        } else {
            primary('d').with(ChordMod::Shift)
        };
        if split.matches_tx(event, tx) && self.can_split() {
            if !tx.key_repeat() {
                if let Some(id) = self.split_anchor(tx.focused()) {
                    self.split_after(id);
                }
            }
            return true;
        }
        if primary('j').with(ChordMod::Shift).matches_tx(event, tx) {
            self.next_attention();
        } else if primary('e').with(ChordMod::Alt).matches_tx(event, tx) {
            self.navigate(if self.page == Page::Editor {
                Page::Session
            } else {
                Page::Editor
            });
        } else if self.page == Page::Editor
            && primary('e').with(ChordMod::Shift).matches_tx(event, tx)
            && self.editor_project().is_some()
        {
            self.editor.toggle_panel();
        } else {
            return false;
        }
        true
    }

    fn find_shortcut(&mut self, event: &KeyEvent, tx: &mut Tx, mac: bool) -> bool {
        if self.page == Page::Editor
            && self.editor.finding()
            && self.focused_shell(tx.focused()).is_none()
            && (primary('g').matches_tx(event, tx)
                || primary('g').with(ChordMod::Shift).matches_tx(event, tx))
        {
            self.editor
                .advance_find(&mut self.drafts, event.mods.shift, tx);
            return true;
        }
        if primary('f')
            .with(if mac { ChordMod::Shift } else { ChordMod::Alt })
            .matches_tx(event, tx)
            && self.can_find_files()
        {
            self.find_in_files(tx);
            return true;
        }
        if self.page == Page::Editor
            && primary('f').matches_tx(event, tx)
            && self.focused_shell(tx.focused()).is_none()
            && self.editor.find_in_file(&self.drafts, tx)
        {
            return true;
        }
        let find = if mac {
            primary('f')
        } else {
            primary('f').with(ChordMod::Shift)
        };
        if find.matches_tx(event, tx) {
            if let Some(id) = self.search_target(tx.focused()) {
                self.find_terminal(id, tx);
                return true;
            }
        }
        false
    }

    pub(super) fn workspace_shortcut(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if self.menu == Menu::Closed && self.text_shortcut(event, tx) {
            return true;
        }
        if self.view_shortcut(event, tx) {
            return true;
        }
        let mac = tx.key_platform() == KeyPlatform::Mac;
        if self.menu == Menu::Closed && self.find_shortcut(event, tx, mac) {
            return true;
        }
        let sidebar = if mac {
            primary('s').with(ChordMod::Ctrl)
        } else {
            primary('b').with(ChordMod::Shift)
        };
        if matches!(self.menu, Menu::Closed | Menu::Projects) && sidebar.matches_tx(event, tx) {
            if !tx.key_repeat() {
                self.toggle_projects(self.window_width);
            }
            return true;
        }
        if self.menu == Menu::Closed
            && self.page == Page::NewChat
            && primary('w').matches_tx(event, tx)
        {
            return tx.key_repeat() || self.cancel_chat_tab();
        }
        if self.menu == Menu::Closed
            && matches!(self.page, Page::Session | Page::Notes)
            && primary('b').with(ChordMod::Alt).matches_tx(event, tx)
        {
            return tx.key_repeat() || self.toggle_side_panel(tx);
        }
        if self.menu != Menu::Closed || !matches!(self.page, Page::Session | Page::Editor) {
            return false;
        }
        let editor = self.page == Page::Editor;
        if let Some(slot) = slot(event, tx) {
            if editor {
                return self.editor.show_tab_at(slot);
            }
            let target = self
                .open_tabs()
                .into_iter()
                .filter(|tab| tab.id().is_some())
                .nth(slot);
            if let Some(tab) = target {
                self.open_tab(tab, tx);
                return true;
            }
            return false;
        }
        let in_terminal = tx.focus_within(live_session::terminal::split::INPUT)
            || tx.focus_within(live_session::terminal::INPUT_KEY)
            || tx.focus_within(live_editor::SESSION_TERMINAL_KEY);
        let terminal = !mac && in_terminal;
        let new_tab = if terminal {
            primary('t').with(ChordMod::Shift)
        } else {
            primary('t')
        };
        if !editor && new_tab.matches_tx(event, tx) && self.can_add_chat_tab() {
            if !tx.key_repeat() {
                self.new_chat_tab(tx);
            }
            return true;
        }
        let mut all = primary('w').with(ChordMod::Alt);
        if !mac {
            all = all.with(ChordMod::Shift);
        }
        let close_all = all.matches_tx(event, tx);
        let close = primary('w').matches_tx(event, tx)
            || (!in_terminal
                && Chord::new(ChordKey::Char('w'))
                    .with(ChordMod::Ctrl)
                    .matches_tx(event, tx));
        if !close_all && (terminal || !close) {
            return false;
        }
        if tx.key_repeat() {
            return true;
        }
        self.close_tabs(close_all, tx)
    }

    pub(super) fn can_review_changes(&self) -> bool {
        self.can_create_chat()
            && self
                .group()
                .zip(self.tab_session())
                .is_some_and(|(group, session)| live_session::supports_changes(group, session))
    }

    pub(crate) fn review_changes(&mut self, tx: &mut Tx) {
        if self.can_review_changes() {
            self.detail
                .show_changes(self.session_room(self.window_width), tx);
        }
    }

    pub(crate) fn open_changed_file(&mut self) {
        let Some((project, _)) = self.project_files() else {
            return;
        };
        let root = project.root;
        let Some((path, line)) = self.detail.change_location(&root) else {
            return;
        };
        self.navigate(Page::Editor);
        self.editor
            .open_project_line(&root, path, Some(line), &self.drafts);
    }

    pub(crate) fn open_changed_path(&mut self, changed: &std::path::Path) {
        let Some((project, _)) = self.project_files() else {
            return;
        };
        let root = project.root;
        let Some(path) = self.detail.project_path(&root, changed) else {
            return;
        };
        self.navigate(Page::Editor);
        self.editor
            .open_project_line(&root, path, None, &self.drafts);
    }

    pub(super) fn toggle_side_panel(&mut self, tx: &mut Tx) -> bool {
        if self.page == Page::Notes {
            return self
                .notes_mut()
                .is_some_and(crate::features::notes::Model::toggle_inspector);
        }
        if self.tab_session().is_none_or(|s| s.id.is_none()) {
            return false;
        }

        self.detail
            .toggle_side(self.session_room(self.window_width), tx);
        true
    }

    pub(super) fn close_tabs(&mut self, close_all: bool, tx: &mut Tx) -> bool {
        if self.inline_draft() {
            return self.cancel_chat_tab();
        }
        if self.page == Page::Editor {
            return self.editor.close_selected(close_all);
        }
        let tabs = self.open_tabs();
        let Some(active) = tabs.iter().find(|tab| self.tab_is_active(tab)).copied() else {
            return false;
        };
        if close_all {
            self.close_open_tabs(&tabs, None, tx);
        } else {
            self.close_open_tab(&active, tx);
        }
        true
    }
}

#[cfg(test)]
#[path = "../../tests/flows/shell_shortcuts/suite.rs"]
mod tests;
