use crate::runtime::extensions::DockItem;
use crate::ui::Load;
use krad_domain::{LineCount, Minimap, PatchStatus, ProblemLens, ProblemSeverity};
use rune::{col, row, El, Tx};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{mpsc::Sender, Arc},
    time::Instant,
};

pub(crate) mod browse;
mod code;
mod document;
mod files;
mod find_in_file;
use find_in_file as find;
mod git;
mod highlight;
mod history;
mod lsp;
pub(crate) mod mention;
mod minimap;
use lsp as language;
mod syntax_lang;
use syntax_lang as languages;
mod language_notice;
mod lens;
mod reload;
pub(crate) use lens::Ask;
pub(crate) use reload::RELOAD;
mod find_in_project;
mod reveal;
pub(crate) mod sheet;
pub(crate) mod typing;
use find_in_project as search;
pub(crate) mod session_file;
pub(crate) mod tab_strip;
mod tabs;
#[cfg(test)]
#[path = "../../tests/flows/editor/suite.rs"]
mod tests;
pub(crate) mod toolchains;
mod tree;
mod utilities;
pub(crate) use utilities::{open_terminal_button, TerminalBody, CHAT_PANEL};

#[cfg(test)]
use files::list;
use files::read_git_head;
use highlight::{highlight_lines, SourceLine};
#[cfg(test)]
pub(crate) use language::Stamp;
pub(crate) use language::{DraftChange, DraftRevision, FixRefused, LanguageSetup, QuickFix};
use reveal::Reveal;
use tabs::Tab;
pub(crate) use tabs::{OpenFiles, SESSION_TERMINAL_KEY};
pub(crate) use tree::icon_palette;

const MAX_TABS: usize = 12;
const PANEL_GAP: f32 = 8.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum UtilityTab {
    #[default]
    Terminal,
    Problems,
    Activity,
    Extension,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Problem {
    pub(crate) severity: ProblemSeverity,
    pub(crate) message: String,
    pub(crate) path: Option<PathBuf>,
    pub(crate) line: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    File,
    Closed,
    Open,
}

#[derive(Clone)]
struct Node {
    path: PathBuf,
    kind: Kind,
    depth: u16,
}

struct ListingResult {
    missing: std::collections::HashSet<PathBuf>,
    nodes: Vec<Node>,
    branch: Option<String>,
}

#[derive(Default)]
pub(crate) struct Model {
    remote: Option<krad_host::HostLink>,
    icons: tree::Icons,
    history: history::History,
    mentions: mention::Mentions,
    search: Option<search::Search>,
    find: Option<find::Find>,
    root: PathBuf,
    tree: Vec<Node>,
    listing: Load<ListingResult>,
    reload: reload::Reload,
    expanding: Option<usize>,
    reveal: Reveal,
    tabs: Vec<Tab>,
    selected: Option<usize>,
    reveal_tab: bool,
    resuming: bool,
    source: Load<Arc<[SourceLine]>>,
    viewed: Rc<sheet::Pane>,
    on_disk: tabs::OnDisk,
    line: Option<usize>,
    detected_branch: Option<String>,
    git: git::Shown,
    language: language::LanguageServers,
    pub(crate) git_branch: Option<String>,
    pub(crate) git_totals: LineCount,
    pub(crate) git_statuses: HashMap<PathBuf, PatchStatus>,
    pub(crate) problems: Vec<Problem>,
    pub(crate) ask: lens::Ask,
    pub(crate) chat_target: Option<krad_domain::SessionId>,
    pub(crate) chat_subtitle: Option<String>,
    tree_width: crate::ui::split::Size,
    chat_width: crate::ui::split::Size,
    terminal_height: crate::ui::split::Size,
    terminal_width: crate::ui::split::Size,
    pub(crate) panel_hidden: bool,
    pub(crate) utility_tab: UtilityTab,
    extension_tabs: Vec<DockItem>,
    pub(crate) problem_lens: ProblemLens,
    pub(crate) minimap: Minimap,
    pub(crate) font_size: Option<krad_domain::FontSize>,
}

pub(crate) fn open_folder_icon(home: &crate::shell::Model, path: &Path) -> El {
    tree::glyph(home, &filename(path), Kind::Open)
}

pub(crate) fn closed_folder_icon(home: &crate::shell::Model, path: &Path) -> El {
    tree::glyph(home, &filename(path), Kind::Closed)
}

pub(crate) fn file_icon(home: &crate::shell::Model, path: &Path) -> El {
    tree::glyph(home, &filename(path), Kind::File)
}

fn filename(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

impl Model {
    pub(crate) fn is_remote(&self) -> bool {
        self.remote.is_some()
    }
    pub(crate) fn set_remote(&mut self, remote: Option<&krad_host::HostLink>) {
        if self.remote.as_ref() != remote {
            *self = Self {
                remote: remote.cloned(),
                mentions: std::mem::take(&mut self.mentions),
                ..Self::default()
            };
        }
    }

    fn link(&self) -> krad_host::HostLink {
        self.remote.clone().unwrap_or(krad_host::HostLink::Local)
    }

    fn expand(&mut self, parent: Option<usize>) {
        let root = self.root.clone();
        let (dir, depth) = parent.and_then(|i| self.tree.get(i)).map_or_else(
            || (PathBuf::new(), 0),
            |node| (node.path.clone(), node.depth.saturating_add(1)),
        );
        let link = self.link();
        let detect_branch = parent.is_none() && link.is_local();
        self.expanding = parent;
        self.listing.start(move || {
            let nodes = files::list_on(&link, &root, &dir, depth)?;
            let branch = detect_branch.then(|| read_git_head(&root)).flatten();
            Ok(ListingResult {
                nodes,
                branch,
                missing: std::collections::HashSet::new(),
            })
        });
    }

    fn activate(&mut self, index: usize, drafts: &crate::features::drafts::Model) {
        let Some(node) = self.tree.get(index) else {
            return;
        };
        match node.kind {
            Kind::File => {
                let path = node.path.clone();
                self.preview_file(path, drafts);
            }
            Kind::Closed => self.expand(Some(index)),
            Kind::Open => {
                let count = self.tree[index + 1..]
                    .iter()
                    .take_while(|child| child.depth > node.depth)
                    .count();
                self.listing = Load::Idle;
                self.expanding = None;
                self.reveal = Reveal::default();
                self.tree.drain(index + 1..index + 1 + count);
                self.tree[index].kind = Kind::Closed;
            }
        }
    }

    pub(crate) fn toggle_panel(&mut self) {
        self.panel_hidden = !self.panel_hidden;
    }

    pub(crate) fn set_utility_tab(&mut self, tab: UtilityTab) {
        self.utility_tab = tab;
        self.panel_hidden = false;
    }

    pub(crate) fn offer_extensions(&mut self, items: Vec<DockItem>) {
        self.extension_tabs = items;
        let is_shown = self.extension_tabs.iter().any(|item| item.is_shown);
        if !is_shown && self.utility_tab == UtilityTab::Extension {
            self.utility_tab = UtilityTab::default();
        }
    }

    fn branch_label(&self) -> String {
        if let Some(branch) = self.git_branch.as_deref().filter(|name| !name.is_empty()) {
            return branch.to_owned();
        }
        if let Some(branch) = self
            .detected_branch
            .as_deref()
            .filter(|name| !name.is_empty())
        {
            return branch.to_owned();
        }
        filename(&self.root)
    }

    fn enter_project(&mut self, root: &Path) {
        let switching_project = !self.root.as_os_str().is_empty();
        root.clone_into(&mut self.root);
        self.history = history::History::default();
        self.tree.clear();
        self.reload = reload::Reload::Idle;
        self.listing = Load::Idle;
        self.expanding = None;
        self.reveal = Reveal::default();
        self.find = None;
        self.tabs.clear();
        self.selected = None;
        self.reveal_tab = false;
        self.resuming = false;
        self.source = Load::Idle;
        self.line = None;
        self.detected_branch = None;
        if switching_project {
            self.search = None;
            self.problems.clear();
        }
        self.language.leave_project();
        self.expand(None);
    }

    pub(crate) fn project_root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn open_project_folder(&mut self, root: &Path, path: &Path) {
        if self.root != root {
            self.enter_project(root);
        }
        self.close_search();
        self.reveal(path, true);
    }
    pub(crate) fn open_project_file(
        &mut self,
        root: &Path,
        relative: PathBuf,
        drafts: &crate::features::drafts::Model,
    ) {
        self.open_project_line(root, relative, None, drafts);
    }

    pub(crate) fn open_project_line(
        &mut self,
        root: &Path,
        relative: PathBuf,
        line: Option<usize>,
        drafts: &crate::features::drafts::Model,
    ) {
        if self.root != root {
            self.enter_project(root);
        }
        self.close_search();
        self.open_at(relative, line, drafts);
    }

    pub(crate) fn poll(&mut self, root: &Path, tx: &mut Tx) -> bool {
        if self.root != root {
            self.enter_project(root);
        }
        self.reveal_hit(tx);
        self.reload_visible();
        let resumed = std::mem::take(&mut self.resuming);
        if resumed {
            self.resume_source();
        }
        let changed = self.listing.poll(tx);
        if let Load::Ready(result) = &mut self.listing {
            if !result.missing.is_empty() {
                for path in &result.missing {
                    self.language.forget_missing(path);
                }
                self.problems.retain(|p| {
                    p.path
                        .as_ref()
                        .is_none_or(|path| !result.missing.contains(path))
                });
            }
            let entries = std::mem::take(&mut result.nodes);
            let branch = result.branch.take();
            if let Some(index) = self.expanding.take() {
                if let Some(node) = self.tree.get_mut(index) {
                    node.kind = Kind::Open;
                    let insertion = index + 1;
                    self.tree.splice(insertion..insertion, entries);
                }
            } else {
                self.tree = entries;
                self.detected_branch = branch;
            }
            self.listing = Load::Idle;
        }
        let revealed = self.advance_reveal(tx);
        if std::mem::take(&mut self.reveal_tab) {
            if let Some(index) = self.selected {
                tab_strip::reveal_tab(index, tx);
            }
        }
        let loaded = self.source.poll(tx);
        if matches!(self.source, Load::Ready(_)) {
            if let Some(line) = self.line.take() {
                if self.opened_match(line) {
                    tx.scroll_center(code::line_key(line));
                } else {
                    tx.scroll_into_view(code::line_key(line));
                }
            }
        }
        let open = self.tabs.iter().map(|tab| tab.path.as_path());
        let diagnosed = self.language.poll(&self.root, open, tx);
        let diagnosed = diagnosed.is_some_and(|problems| {
            self.problems = problems;
            true
        });
        let searched = self.poll_search(tx);
        resumed || searched || loaded || changed || revealed || diagnosed
    }

    pub(crate) fn use_language(&mut self, setup: Option<LanguageSetup>) -> bool {
        if !self.language.use_setup(setup) {
            return false;
        }
        self.problems = self.language.problems();
        true
    }

    pub(crate) fn language_waker(&mut self, wake: Option<rune::Waker>) {
        self.language.waker = wake.map(language::server_waker);
    }

    pub(crate) fn draft_sink(&self) -> Sender<DraftChange> {
        self.language.draft_sink()
    }

    pub(crate) fn selected_path(&self) -> Option<&Path> {
        self.selected
            .and_then(|i| self.tabs.get(i))
            .map(|tab| tab.path.as_path())
    }

    pub(crate) fn ask_fix(&mut self, index: usize) {
        let Some(problem) = self.problems.get(index).cloned() else {
            return;
        };
        self.show_fixes(&problem);
    }

    fn show_fixes(&mut self, problem: &Problem) {
        self.set_utility_tab(UtilityTab::Problems);
        self.language.ask_fix(&self.root, problem, Instant::now());
    }

    pub(crate) fn choose_fix(
        &mut self,
        choice: usize,
        drafts: &mut crate::features::drafts::Model,
    ) {
        let fix = match self.language.chosen_fix(choice) {
            Ok(fix) => fix,
            Err(refused) => return self.language.settle_fix(Err(refused)),
        };
        self.apply_fix(fix, drafts);
    }

    pub(crate) fn finish_fix(&mut self, drafts: &mut crate::features::drafts::Model) -> bool {
        let Some(language::FixState::Opening(fix)) = self.language.fixing().map(|f| &f.state)
        else {
            return false;
        };
        if drafts.opening(&fix.relative) {
            return false;
        }
        if !drafts.is_open(&fix.relative) || fix.root != self.root {
            self.language.settle_fix(Err(FixRefused::Unavailable));
        } else {
            self.apply_fix(fix.clone(), drafts);
        }
        true
    }

    fn apply_fix(&mut self, fix: QuickFix, drafts: &mut crate::features::drafts::Model) {
        let applied = drafts.apply_fix(&fix);
        if applied == Err(FixRefused::Opening) {
            self.language.wait_for_draft(fix);
            return;
        }
        self.language
            .settle_fix(applied.map(|()| fix.title.clone()));
        if applied.is_ok() && fix.root == self.root {
            self.open_at(fix.relative, fix.line, drafts);
        }
    }

    pub(crate) fn dismiss_fix(&mut self) {
        self.language.dismiss_fix();
    }

    pub(crate) fn reload_saved(&mut self, relative: &Path, text: &str) {
        if self.selected_path() == Some(relative) {
            self.invalidate_preview_search();
            self.source = Load::Ready(highlight_lines(relative, text).into());
        }
    }
}

#[cfg(test)]
pub(crate) fn view(model: &Model, edits: &crate::features::drafts::Model) -> El {
    col()
        .grow(1.)
        .min_h(0.)
        .children(tab_strip::view(model, edits, crate::WINDOW.0))
        .child(view_full(
            model,
            edits,
            None,
            None,
            &[],
            crate::WINDOW,
            None,
        ))
}

struct Columns {
    available: f32,
    tree_min: f32,
    chat_min: f32,
    side_limit: f32,
    tree: f32,
    chat_max: f32,
    chat_width: f32,
}

fn columns(model: &Model, width: f32, has_chat: bool) -> Columns {
    let gaps = if has_chat { 2. * PANEL_GAP } else { PANEL_GAP };
    let available = (width - gaps).max(0.);
    let tree_min = 176_f32.min(available * 0.23);
    let chat_min = if has_chat {
        300_f32.min(available * 0.37)
    } else {
        0.
    };
    let side_limit = available - 340_f32.min(available * 0.4);
    let tree = model
        .tree_width
        .value(250., tree_min, (side_limit - chat_min).max(tree_min));
    let chat_max = (side_limit - tree).max(chat_min);
    let chat_width = if has_chat {
        model.chat_width.value(380., chat_min, chat_max)
    } else {
        0.
    };
    Columns {
        available,
        tree_min,
        chat_min,
        side_limit,
        tree,
        chat_max,
        chat_width,
    }
}

pub(crate) fn chat_panel_width(model: &Model, width: f32) -> f32 {
    columns(model, width, true).chat_width
}

pub(crate) fn view_full(
    model: &Model,
    edits: &crate::features::drafts::Model,
    terminal: Option<TerminalBody>,
    chat: Option<El>,
    activity: &[String],
    (width, height): (f32, f32),
    terminal_actions: Option<El>,
) -> El {
    use crate::ui::split::{divider, Axis};
    let Columns {
        available,
        tree_min,
        chat_min,
        side_limit,
        tree,
        chat_max,
        chat_width,
    } = columns(model, width, chat.is_some());
    let mut center = col()
        .key("editor-center")
        .grow(1.)
        .min_w(0.)
        .min_h(0.)
        .child(code::view(model, edits));
    if !model.panel_hidden {
        let max = (height - PANEL_GAP - 180.).max(0.);
        let min = 96_f32.min(max);
        let h = model.terminal_height.value(180., min, max);
        center = center
            .child(divider("Resize terminal", Axis::Bottom, h, min, max, |s| {
                &mut s.home.editor.terminal_height
            }))
            .child(utilities::drawer(
                model,
                terminal,
                activity,
                available - tree - chat_width,
                h,
                terminal_actions,
            ));
    }
    let root = row()
        .key("live-editor-root")
        .grow(1.)
        .min_w(0.)
        .min_h(0.)
        .child(
            crate::ui::widgets::clipped_panel()
                .key("project-files")
                .w(tree)
                .padding(8.)
                .child(tree::view(model)),
        )
        .child(divider(
            "Resize project files",
            Axis::Left,
            tree,
            tree_min,
            (side_limit - chat_width).max(tree_min),
            |s| &mut s.home.editor.tree_width,
        ))
        .child(center);
    match chat {
        Some(live) => root
            .child(divider(
                "Resize editor chat",
                Axis::Right,
                chat_width,
                chat_min,
                chat_max,
                |s| &mut s.home.editor.chat_width,
            ))
            .child(utilities::chat_panel(model, live, chat_width)),
        None => root,
    }
}
