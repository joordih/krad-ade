use super::Model;
use crate::{
    features::palette::{self, Outcome},
    features::session::terminal,
    Page,
};
use krad_domain::TerminalId;

impl Model {
    pub(super) fn visible_shell(&self, split: bool) -> Option<TerminalId> {
        if !matches!(self.page, Page::Session | Page::Editor) {
            return None;
        }
        let session = self.group()?.sessions.get(self.selected()?)?;
        let index = if split
            && self.split_views > 0
            && (self.page == Page::Session || self.detail.split.editor.is_some())
        {
            self.detail.split_index(session)?
        } else if !split && self.terminal_views > 0 {
            self.detail.shell(session)?
        } else {
            return None;
        };
        Some(session.panes.get(index)?.id)
    }

    pub(super) fn focused_shell(&self, focus: Option<&str>) -> Option<TerminalId> {
        match focus? {
            terminal::split::INPUT | terminal::split::SEARCH => self.visible_shell(true),
            terminal::INPUT_KEY | terminal::FIELD => self.visible_shell(false),
            _ => None,
        }
    }

    pub(super) fn search_target(&self, focus: Option<&str>) -> Option<TerminalId> {
        self.focused_shell(focus)
            .or_else(|| self.visible_shell(false))
            .or_else(|| self.visible_shell(true))
    }

    pub(super) fn split_anchor(&self, focus: Option<&str>) -> Option<TerminalId> {
        let session = self.tab_session()?;
        self.focused_shell(focus)
            .or_else(|| Some(session.panes.get(self.detail.active(session)?)?.id))
    }

    pub(super) fn terminal_controls(
        &self,
        palette: &mut palette::Model,
        platform: rune::KeyPlatform,
        focus: Option<&str>,
    ) {
        let mac = platform == rune::KeyPlatform::Mac;
        if platform == rune::KeyPlatform::Windows && self.can_create() && self.can_split() {
            if let Some(id) = self.split_anchor(None) {
                palette.add_control(
                    "New WSL terminal (bash)",
                    "Default distribution · Home folder",
                    "",
                    Outcome::NewWsl(id),
                );
            }
        }
        if let Some(id) = self.search_target(focus) {
            palette.add_control(
                "Find in terminal",
                "Search terminal output",
                if mac { "⌘F" } else { "Ctrl+Shift+F" },
                Outcome::FindInTerminal(id),
            );
            if self.can_close_shell()
                && (self.focused_shell(focus) == Some(id) || self.split_anchor(None) == Some(id))
            {
                palette.add_control(
                    "Close focused terminal",
                    "Stop the shell and remove its tab…",
                    "",
                    Outcome::CloseTerminal(id),
                );
            }
            if self.can_rename() && !self.bridge.read_only() {
                palette.add_control(
                    "Rename focused terminal",
                    "Change the terminal tab title",
                    "",
                    Outcome::RenameTerminal(id),
                );
            }
        }
        if let Some(id) = self.split_anchor(focus).filter(|_| self.can_split()) {
            palette.add_control(
                "Split terminal",
                "New shell beside this pane",
                if mac { "⌘D" } else { "Ctrl+Shift+D" },
                Outcome::SplitTerminal(id),
            );
        }
    }
}
