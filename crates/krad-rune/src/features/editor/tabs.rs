use super::{files::read_on, Model, MAX_TABS};
use crate::{features::drafts, ui::Load};
use std::path::{Path, PathBuf};

pub(crate) const SESSION_TERMINAL_KEY: &str = "editor-session-terminal";

pub(crate) struct OpenFiles {
    tabs: Vec<Tab>,
    selected: Option<usize>,
    history: super::history::History,
    utility_tab: super::UtilityTab,
    collapsed: bool,
    tree_width: crate::ui::split::Size,
    chat_width: crate::ui::split::Size,
    terminal_height: crate::ui::split::Size,
}

pub(super) struct Tab {
    pub(super) path: PathBuf,
    pub(super) preview: bool,
}

pub(super) fn has_draft(drafts: &drafts::Model, path: &Path) -> bool {
    drafts.has_draft(path)
}

#[derive(Default, PartialEq, Eq)]
pub(super) enum OnDisk {
    #[default]
    Read,
    Unread,
}

impl Model {
    pub(crate) fn has_open_files(&self) -> bool {
        !self.tabs.is_empty()
    }

    pub(crate) fn into_open_files(self, root: &Path) -> Option<OpenFiles> {
        if self.root != root || root.as_os_str().is_empty() {
            return None;
        }
        Some(OpenFiles {
            tabs: self.tabs,
            selected: self.selected,
            history: self.history,
            utility_tab: self.utility_tab,
            collapsed: self.panel_hidden,
            tree_width: self.tree_width,
            chat_width: self.chat_width,
            terminal_height: self.terminal_height,
        })
    }

    pub(crate) fn restore_files(&mut self, root: &Path, files: OpenFiles) {
        self.enter_project(root);
        self.resuming = files.selected.is_some();
        self.tabs = files.tabs;
        self.selected = files.selected;
        self.history = files.history;
        self.utility_tab = files.utility_tab;
        self.panel_hidden = files.collapsed;
        self.tree_width = files.tree_width;
        self.chat_width = files.chat_width;
        self.terminal_height = files.terminal_height;
    }

    pub(crate) fn sync_documents(&mut self, drafts: &mut drafts::Model) {
        if !drafts.is_in(&self.root) {
            return;
        }
        if let Some(tab) = self.selected.and_then(|index| self.tabs.get_mut(index)) {
            drafts.show(&tab.path);
            if std::mem::take(&mut self.on_disk) == OnDisk::Unread {
                drafts.refresh(&tab.path);
            }
            tab.preview &= !has_draft(drafts, &tab.path);
        }
        drafts.keep(|path| self.tabs.iter().any(|tab| tab.path == path));
    }

    pub(super) fn resume_source(&mut self) {
        if matches!(self.source, Load::Idle) {
            if let Some(path) = self.selected_path().map(Path::to_owned) {
                self.reveal(&path, false);
                self.load_source(path);
            }
        }
    }

    fn tab_of(&self, path: &Path) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.path == path)
    }

    fn viewer(&self, drafts: &drafts::Model) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.preview && !has_draft(drafts, &tab.path))
    }
    pub(crate) fn has_viewer(&self, drafts: &drafts::Model) -> bool {
        self.viewer(drafts).is_some()
    }
    pub(crate) fn close_viewer(&mut self, drafts: &drafts::Model) {
        if let Some(index) = self.viewer(drafts) {
            self.close_tab(index);
        }
    }

    pub(super) fn preview_file(&mut self, path: PathBuf, drafts: &drafts::Model) {
        if let Some(index) = self.tab_of(&path) {
            self.press_tab(index);
            return;
        }
        if let Some(index) = self.tabs.iter().position(|tab| tab.preview) {
            if !has_draft(drafts, &self.tabs[index].path) {
                self.tabs[index].path = path;
                self.select(index);
                return;
            }
            self.tabs[index].preview = false;
        }
        self.push(
            Tab {
                path,
                preview: true,
            },
            drafts,
        );
    }

    pub(super) fn open_file(&mut self, path: PathBuf, drafts: &drafts::Model) {
        if let Some(index) = self.tab_of(&path) {
            self.tabs[index].preview = false;
            self.select(index);
            return;
        }
        self.push(
            Tab {
                path,
                preview: false,
            },
            drafts,
        );
    }

    pub(super) fn open_at(&mut self, path: PathBuf, line: Option<usize>, drafts: &drafts::Model) {
        self.reveal(&path, false);
        self.open_file(path, drafts);
        self.line = line.filter(|&line| line > 0);
    }

    fn push(&mut self, tab: Tab, drafts: &drafts::Model) {
        if self.tabs.len() >= MAX_TABS {
            if let Some(oldest) = self
                .tabs
                .iter()
                .position(|tab| !has_draft(drafts, &tab.path))
            {
                self.tabs.remove(oldest);
            }
        }
        self.tabs.push(tab);
        self.select(self.tabs.len() - 1);
    }

    pub(super) fn press_tab(&mut self, index: usize) {
        if self.selected != Some(index) {
            self.select(index);
            return;
        }
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.preview = false;
        }
    }

    pub(crate) fn close_selected(&mut self, all: bool) -> bool {
        let Some(index) = self.selected else {
            return false;
        };
        if all {
            self.tabs.clear();
            self.clear_selection();
        } else {
            self.close_tab(index);
        }
        true
    }

    pub(crate) fn show_tab_at(&mut self, slot: usize) -> bool {
        if slot >= self.tabs.len() {
            return false;
        }
        if self.selected == Some(slot) {
            self.reveal_tab = true;
        } else {
            self.select(slot);
        }
        true
    }

    pub(super) fn clear_selection(&mut self) {
        self.find = None;
        self.selected = None;
        self.reveal_tab = false;
        self.source = Load::Idle;
        self.line = None;
    }

    pub(super) fn close_tab(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.clear_selection();
            return;
        }
        match self.selected {
            Some(active) if active == index => {
                let next = index.min(self.tabs.len() - 1);
                self.select(next);
            }
            Some(active) if active > index => {
                self.selected = Some(active - 1);
                self.reveal_tab = true;
            }
            _ => {}
        }
    }

    pub(super) fn select(&mut self, index: usize) {
        let Some(path) = self.tabs.get(index).map(|tab| tab.path.clone()) else {
            return;
        };
        self.find = None;
        self.history.select();
        self.selected = Some(index);
        self.line = None;
        self.load_source(path);
    }

    pub(super) fn load_source(&mut self, path: PathBuf) {
        self.invalidate_preview_search();
        let root = self.root.clone();
        self.reveal_tab = true;
        let link = self.link();
        self.on_disk = OnDisk::Unread;
        self.viewed = std::rc::Rc::default();
        self.source
            .start(move || read_on(&link, &root, &path).map(Into::into));
    }
}
