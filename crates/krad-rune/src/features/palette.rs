mod view;
#[cfg(test)]
use crate::runtime::profile::{Group, Session};
use crate::{
    runtime::profile::{Environment, SessionFilter},
    ui::tokens::{ink, label, mono, DIM, FG},
    Page, State,
};
use rune::{
    col, el, row, spacer, text_input, Color, El, Key, KeyEvent, ScrollSpec, TextEdit, TextStyle, Tx,
};
#[cfg(test)]
use std::path::{Path, PathBuf};
#[cfg(test)]
use view::open_file;
pub(crate) use view::view;

pub(crate) mod chat;
mod files;
#[cfg(test)]
pub(crate) use files::tests::Project as TestProject;
pub(crate) mod notes;
mod results;
use results::Results;
pub(crate) const LIST: &str = "palette-list";

pub(crate) use files::FileTarget;

pub(crate) const QUERY_KEY: &str = "palette-query";
const MODAL_WIDTH: f32 = 640.;
const MODAL_TOP: f32 = 140.;
const MODAL_RADIUS: f32 = 12.;
const MODAL_BG: u32 = 0x001c_1c1c;
const SELECTION_BG: u32 = 0x002e_2e2e;
const PLACEHOLDER: u32 = 0x0075_7575;
const BADGE_BG: u32 = 0x003a_3a3a;
const BADGE_FG: u32 = 0x00db_dbdb;
const LIST_INSET: f32 = 6.;
const GROUP_HEIGHT: f32 = 28.;
const ROW_HEIGHT: f32 = 36.;
const VISIBLE_ROWS: usize = 12;
const SEARCH_HEIGHT: f32 = 48.;
const MAX_LIST_HEIGHT: f32 = 420.;
const EMPTY_MESSAGE: &str = "No matching commands, sessions or files";
const INDEX_FAILED: &str = "Could not list project files. Reopen search to retry.";
const INDEXING_MESSAGE: &str = "Indexing project files…";

pub(crate) struct Model {
    pub(crate) open: bool,
    pub(crate) query: TextEdit,
    pub(crate) selected: usize,
    pub(crate) hover: Option<usize>,
    chat: Option<chat::Search>,
    notes: Box<notes::Search>,
    files: files::Index,
    workspace: Vec<Entry>,
    matches: SessionFilter,
    opening: Option<FileTarget>,
    origin: Option<String>,
    platform: rune::KeyPlatform,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            open: false,
            query: TextEdit::new(""),
            selected: 0,
            hover: None,
            chat: None,
            notes: Box::default(),
            files: files::Index::default(),
            workspace: Vec::new(),
            matches: SessionFilter::default(),
            opening: None,
            origin: None,
            platform: rune::KeyPlatform::current(),
        }
    }
}

impl Model {
    pub(crate) fn open(&mut self, tx: &mut Tx) {
        self.platform = tx.key_platform();
        self.origin = tx.focused().map(str::to_owned);
        self.open = true;
        self.chat = None;
        self.notes.reset("");
        self.query = TextEdit::new("");
        self.selected = 0;
        self.hover = None;
        self.opening = None;
        self.invalidate_sessions();
        self.workspace.clear();
        self.files.track(None);
        tx.focus(QUERY_KEY, false);
    }

    pub(crate) fn ask(&mut self, query: &str) {
        self.query = TextEdit::new(query);
        self.reset_selection();
    }

    pub(crate) fn add_control(
        &mut self,
        title: &str,
        subtitle: &str,
        shortcut: &'static str,
        action: Outcome,
    ) {
        self.workspace.push(Entry {
            marks: Vec::new(),
            group: "Workspace",
            badge: None,
            title: title.into(),
            subtitle: subtitle.into(),
            shortcut,
            action: Action::Run(action),
        });
    }

    pub(crate) fn take_origin(&mut self) -> Option<String> {
        self.origin.take()
    }

    pub(crate) fn cancel(&mut self, tx: &mut Tx) {
        if let Some(key) = self.origin.take() {
            tx.focus(key, false);
        }
        self.close();
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
        self.chat = None;
        self.notes.reset("");
        self.invalidate_sessions();
        self.files.track(None);
        self.hover = None;
    }

    pub(crate) fn invalidate_sessions(&mut self) {
        self.matches.invalidate();
    }

    pub(crate) fn reset_selection(&mut self) {
        self.selected = 0;
        self.hover = None;
        if let Some(chat) = &mut self.chat {
            chat.reset(&self.query.text);
        }
        self.files.update(&self.query.text);
        self.notes.reset(&self.query.text);
    }

    pub(crate) fn set_hover(&mut self, index: usize, over: bool) {
        if over {
            self.hover = Some(index);
        } else if self.hover == Some(index) {
            self.hover = None;
        }
    }

    pub(crate) fn wants_files(&self) -> bool {
        self.open
            && !self.chat.as_ref().is_some_and(|chat| chat.all)
            && !self.query.text.trim().is_empty()
    }

    fn sync_files(&mut self, home: &crate::shell::Model) -> bool {
        let scope = self.wants_files().then(|| home.project_files()).flatten();
        self.files.track(scope)
    }

    pub(crate) fn poll_files(&mut self, home: &crate::shell::Model, tx: &mut Tx) -> bool {
        let changed = self.sync_files(home);
        if changed {
            self.hover = None;
            self.files.update(&self.query.text);
        }
        if !self.files.indexing() {
            return changed;
        }
        if self.files.poll() {
            self.hover = None;
            return true;
        }
        tx.wake_after(std::time::Duration::from_millis(32));
        changed
    }

    fn empty_message(&self) -> &'static str {
        if let Some(chat) = self.chat.as_ref().filter(|chat| chat.all) {
            chat.status()
        } else if self.notes.busy() {
            "Searching notes…"
        } else if self.files.failed {
            INDEX_FAILED
        } else if self.files.indexing() {
            INDEXING_MESSAGE
        } else {
            EMPTY_MESSAGE
        }
    }

    pub(crate) fn take_opening(&mut self) -> Option<FileTarget> {
        self.opening.take()
    }

    #[cfg(test)]
    fn items(&self, env: Option<&Environment>) -> Vec<Entry> {
        let results = Results::new(self, env);
        (0..results.len())
            .filter_map(|i| results.entry(env, i))
            .collect()
    }

    pub(crate) fn key(&mut self, event: &KeyEvent, env: Option<&Environment>) -> KeyAction {
        if !self.open {
            return KeyAction::Ignored;
        }
        if !matches!(event.key, Key::Up | Key::Down | Key::Enter | Key::Escape) {
            return KeyAction::Ignored;
        }
        let items = Results::new(self, env);
        let count = items.len();
        if matches!(event.key, Key::Up | Key::Down | Key::Enter) {
            if let Some(index) = self.hover.take() {
                self.selected = index;
            }
        }
        match event.key {
            Key::Escape => {
                self.close();
                KeyAction::Handled
            }
            Key::Down => {
                if count > 0 {
                    let current = self.selected.min(count - 1);
                    self.selected = (current + 1) % count;
                }
                KeyAction::Handled
            }
            Key::Up => {
                if count > 0 {
                    let current = self.selected.min(count - 1);
                    self.selected = (current + count - 1) % count;
                }
                KeyAction::Handled
            }
            Key::Enter => {
                let Some(entry) = items.entry(env, self.selected.min(count.saturating_sub(1)))
                else {
                    return KeyAction::Handled;
                };
                if !matches!(entry.action, Action::Message(..)) {
                    self.close();
                }
                match entry.action {
                    Action::Note(hit) => KeyAction::Note(hit),
                    Action::Run(outcome) => KeyAction::Select(outcome),
                    Action::Message(chat, index) => KeyAction::Message(chat, index),
                    Action::Open(target) => {
                        self.opening = Some(target);
                        KeyAction::Handled
                    }
                }
            }
            _ => KeyAction::Ignored,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum KeyAction {
    Note(notes::Hit),
    Message(krad_protocol::AgentRef, usize),
    Ignored,
    Handled,
    Select(Outcome),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    OpenSession {
        group: usize,
        session: usize,
    },
    Navigate(Page),
    NewChat,
    ToggleAttention,
    NextAttention,
    History(krad_domain::NavigationStep),
    ToggleEditorPanel,
    ToggleUsage,
    ToggleFps,
    Extension(usize),
    CheckUpdates,
    ToggleMinimap,
    Activation,
    ReloadWorkspace,
    Toolchain,
    CloseViewer,
    ToggleSidebar,
    ToggleAppearance,
    HatchKraddie,
    Archive,
    RenameWorkspace,
    CloseWorkspace,
    RemoveProject,
    Agent,
    Templates,
    Issues,
    RemoveWorktree,
    OpenFolder(crate::shell::FolderAction),
    NewMachine(usize),
    TextSize(crate::shell::text_size::Step, krad_domain::TerminalId),
    ToggleSidePanel,
    ReviewChanges,
    Cloud(crate::runtime::bridge::cloud::Action),
    CloudStatus,
    Transfer(
        crate::runtime::bridge::cloud::transfer::Mode,
        krad_domain::CloudRunnerId,
    ),
    CloudRunners,
    TransferStatus,
    NewWsl(krad_domain::TerminalId),
    SplitTerminal(krad_domain::TerminalId),
    RenameTerminal(krad_domain::TerminalId),
    CloseTerminal(krad_domain::TerminalId),
    NewChatTab,
    ComposeTab,
    FindInChat,
    FindInFiles,
    FindInTerminal(krad_domain::TerminalId),
    CloseTab,
    CloseAllTabs,
    Refresh,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Note(notes::Hit),
    Message(krad_protocol::AgentRef, usize),
    Run(Outcome),
    Open(FileTarget),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    marks: Vec<std::ops::Range<usize>>,
    pub(crate) group: &'static str,
    pub(crate) badge: Option<String>,
    pub(crate) title: String,
    pub(crate) subtitle: String,
    pub(crate) shortcut: &'static str,
    pub(crate) action: Action,
}

#[derive(Clone, Copy)]
pub(crate) struct Handlers {
    pub(crate) select: fn(&mut State, Outcome, &mut Tx),
    pub(crate) close: fn(&mut State, &mut Tx),
    pub(crate) hover: fn(&mut State, usize, bool),
    pub(crate) edit: fn(&mut State) -> &mut TextEdit,
    pub(crate) change: fn(&mut State),
    pub(crate) key: fn(&mut State, &KeyEvent, &mut Tx) -> bool,
}

fn group_badge(name: &str) -> String {
    name.chars()
        .find(|ch| ch.is_alphanumeric())
        .map_or_else(|| "S".to_owned(), |ch| ch.to_uppercase().to_string())
}

fn view_matches(title: &str, subtitle: &str, shortcut: &str, query: &str) -> bool {
    query.is_empty()
        || title.to_lowercase().contains(query)
        || subtitle.to_lowercase().contains(query)
        || shortcut.to_lowercase().contains(query)
}

pub(crate) const fn settings_hint(platform: rune::KeyPlatform) -> &'static str {
    if matches!(platform, rune::KeyPlatform::Mac) {
        "⌘,"
    } else {
        "Ctrl+,"
    }
}

fn view_entries(
    env: Option<&Environment>,
    needle: &str,
    platform: rune::KeyPlatform,
) -> Vec<Entry> {
    let mut results = Vec::new();
    let new_chat_subtitle = env.map_or_else(
        || "Start a new chat".to_owned(),
        |environment| format!("in {}", environment.name),
    );
    let views = [
        (
            "New session",
            new_chat_subtitle.as_str(),
            "⌘N",
            Outcome::NewChat,
        ),
        (
            "Review",
            "Changes and comments",
            "",
            Outcome::Navigate(Page::Review),
        ),
        ("Notes", "Project vault", "", Outcome::Navigate(Page::Notes)),
        (
            "Kraddies",
            "Toggle Kraddies view · Companions and memory",
            "",
            Outcome::Navigate(Page::Kraddie),
        ),
        (
            "Automations",
            "Toggle automations view · Manual runs only",
            "",
            Outcome::Navigate(Page::Automations),
        ),
        (
            "Variants",
            "Parallel agent runs",
            "",
            Outcome::Navigate(Page::Variants),
        ),
        (
            "Editor",
            "Files and diffs",
            "⌘E",
            Outcome::Navigate(Page::Editor),
        ),
        (
            "Settings",
            "Preferences",
            settings_hint(platform),
            Outcome::Navigate(Page::Settings),
        ),
        (
            "Check for updates",
            "Check the latest signed Krad release",
            "",
            Outcome::CheckUpdates,
        ),
        (
            "Attention inbox",
            "Waiting requests",
            "⇧⌘A",
            Outcome::ToggleAttention,
        ),
        ("Refresh workspace", "Reload state", "⌘R", Outcome::Refresh),
    ];
    for (title, subtitle, shortcut, outcome) in views {
        if matches!(outcome, Outcome::Navigate(page) if !page.available()) {
            continue;
        }
        if view_matches(title, subtitle, shortcut, needle) {
            results.push(Entry {
                marks: Vec::new(),
                group: "Views",
                badge: None,
                title: title.to_owned(),
                subtitle: subtitle.to_owned(),
                shortcut,
                action: Action::Run(outcome),
            });
        }
    }
    results
}

#[cfg(test)]
mod tests;
