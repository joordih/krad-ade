use super::{Load, Menu, Model};
use crate::{features::kraddies as live_kraddies, features::session as live_session, Page};
use rune::{Key, KeyEvent, Tx};

impl Menu {
    fn trigger(self) -> Option<&'static str> {
        match self {
            Self::Views => Some("Change view"),
            Self::EditorAgents => Some("editor-chat-agents"),
            Self::EditorTerminals => Some(super::editor_terminals::TRIGGER),
            Self::EditorChat => Some(super::editor_chat::HEADER),
            Self::Sessions => Some("All sessions"),
            _ => None,
        }
    }
}

impl Model {
    pub(super) fn arcade_visible(&self) -> bool {
        self.page == Page::NewChat
            && self.menu == Menu::Closed
            && self.group().is_some()
            && self.display.arcade_enabled()
    }

    fn save_active_draft(&mut self) -> bool {
        let path = match self.page {
            Page::Notes => self.notes_mut().and_then(|model| model.selected_path()),
            Page::Editor => self.editor.selected_path().map(std::path::Path::to_owned),
            Page::Session => self
                .session_file
                .document_path(&self.drafts)
                .map(std::path::Path::to_owned),
            _ => None,
        };
        path.is_some_and(|path| self.drafts.save(&path, &self.bridge))
    }

    pub(crate) fn key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if self.page == Page::Session && event.key == Key::Escape && self.detail.close_raw() {
            tx.focus("Raw context", true);
            return true;
        }
        if self.menu == Menu::Closed
            && (self.terminal_views > 0 || self.split_views > 0)
            && live_session::terminal::copy_output(self.detail.terminal.copy_mode, event, tx)
        {
            return true;
        }
        if self.switch_escape(event, tx) || (self.arcade_visible() && self.arcade.key(event, tx)) {
            return true;
        }
        if self.workspace_shortcut(event, tx) {
            return true;
        }
        if event.mods.cmd && event.mods.alt {
            return false;
        }
        if event.is_command('s') {
            return self.save_active_draft();
        }
        if event.is_command('n') {
            self.new_chat(tx);
        } else if event.is_command('r') {
            if self.creation.pending()
                || self.folder.pending()
                || self.rename.pending()
                || self.removal.pending()
                || self.workspace_close.pending()
                || self.closing.pending()
                || self.templates.pending()
                || self.archive.pending()
                || self.transferring()
                || matches!(self.cloud.result, Load::Pending(_))
            {
                return true;
            }
            self.display.reload();
            self.bridge.retry();
            self.restore = self.environment().map(|env| {
                (
                    env.id.clone(),
                    self.group()
                        .map_or_else(std::path::PathBuf::new, |g| g.root.clone()),
                )
            });
            self.select_group(0);
            *self.kraddies = live_kraddies::Model::default();
            self.settings = Load::Idle;
            self.profile = Load::Idle;
        } else if event.is_command('e') {
            self.navigate(if self.page == Page::Editor {
                Page::Session
            } else {
                Page::Editor
            });
        } else if event.key == Key::Escape {
            if self.menu == Menu::CloseWorkspace {
                self.dismiss_workspace_close(tx);
            } else if self.menu == Menu::Team {
                self.dismiss_team(tx);
            } else if matches!(self.menu, Menu::RemoveProject | Menu::GroupRail { .. }) {
                self.dismiss_removal(tx);
            } else if matches!(self.menu, Menu::Archive | Menu::Rail { .. }) {
                self.dismiss_archive(tx);
            } else if self.menu == Menu::SessionSearch {
                self.menu = Menu::Closed;
                self.search = None;
                tx.focus("Search sessions", false);
            } else if self.menu == Menu::Transfer {
                self.dismiss_transfer();
            } else if let Some(trigger) = self.menu.trigger() {
                self.menu = Menu::Closed;
                tx.focus(trigger, false);
            } else if let Menu::Tab { tab, .. } = self.menu {
                self.menu = Menu::Closed;
                tx.focus(tab.key(), false);
            } else if self.detail.close_menu() {
            } else if self.menu != Menu::Closed {
                self.menu = Menu::Closed;
            } else if self.page == Page::Variants && self.variants.close_diff() {
            } else if matches!(self.page, Page::Session | Page::Editor)
                && self.chat.close_popovers()
            {
                tx.focus("chat-draft", false);
            } else if self.page == Page::NewChat && self.start_chat.dismiss_picker() {
                tx.focus("new-chat-draft", false);
            } else if self.page == Page::Editor && self.editor.close_find(&self.drafts, tx) {
            } else if self.page == Page::Settings {
                self.leave_settings(tx);
            } else if matches!(self.page, Page::Editor | Page::Variants | Page::NewChat) {
                self.back_to_sessions();
            } else {
                return self.kraddies.close();
            }
        } else {
            return false;
        }
        true
    }
}
