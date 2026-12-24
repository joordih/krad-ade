mod diff;
mod files;
use crate::ui::glyphs::{Glyph, Mark};
pub(crate) use files::list_width;
mod listing;
mod toolbar;
use crate::ui::syntax::{tokenize, Language};
use diff::{DiffRow, Prepared};
use listing::ListRow;

use crate::{
    ui::tokens::{button, icon, ink, label, mono, DIM, FG, PANEL, RAISED, SOFT},
    State,
};
use krad_domain::{
    AnchorState, DiffComment, DiffSide, FilePatch, Hunk, HunkLineKind, LineCount, PatchBody,
    PatchStatus, SessionChanges,
};
use krad_store::FileArrangement;
use rune::{col, el, rich, row, spacer, El, GrowthSpec, ScrollSpec, Span, TextStyle};
use std::{
    collections::HashSet,
    hash::{DefaultHasher, Hash, Hasher},
    ops::Range,
    path::{Path, PathBuf},
};

const GREEN: u32 = 0x006b_d586;
const RED: u32 = 0x00f1_7471;
const GOLD: u32 = 0x00fd_e280;
const ADDED_BG: u32 = 0x0000_1401;
const REMOVED_BG: u32 = 0x0024_0200;
const ADDED_EDGE: u32 = 0x0049_c970;
const ADDED_MARK: u32 = 0x0001_2902;
const REMOVED_MARK: u32 = 0x0043_0501;
const GAP_BG: u32 = 0x001a_1a1a;
const DIFF_FONT: f32 = 12.5;
const ROW_HEIGHT: f32 = 22.;
const LINE_HEIGHT: f32 = 20.;
const GUTTER_WIDTH: f32 = 44.;
const GUTTER_PAD: f32 = 14.;
const DIGIT_WIDTH: f32 = 7.5;
const EDGE_WIDTH: f32 = 2.;
const GAP_HEIGHT: f32 = 28.;
const LIST_ROW_HEIGHT: f32 = 28.;

const DIFF_LIST_KEY: &str = "session-diff-line-rows";
pub(super) const OPEN_FILE: &str = "Open changed file in editor";
const OPEN_ICON: Mark = Mark::new(Glyph::External, "M9 2h5v5M14 2 7 9M6 3H3v10h10v-3");
#[cfg(debug_assertions)]
const SAMPLE: &str = include_str!("changes/sample.patch");
const FOLD: &str = "session-diff-fold";

fn changed_ranges(removed: &str, added: &str) -> (Option<Range<usize>>, Option<Range<usize>>) {
    if removed == added {
        return (None, None);
    }
    let prefix: usize = removed
        .chars()
        .zip(added.chars())
        .take_while(|(left, right)| left == right)
        .map(|(ch, _)| ch.len_utf8())
        .sum();
    let suffix: usize = removed[prefix..]
        .chars()
        .rev()
        .zip(added[prefix..].chars().rev())
        .take_while(|(left, right)| left == right)
        .map(|(ch, _)| ch.len_utf8())
        .sum();
    let removed_end = removed.len() - suffix;
    let added_end = added.len() - suffix;
    (
        (prefix < removed_end).then_some(prefix..removed_end),
        (prefix < added_end).then_some(prefix..added_end),
    )
}

#[derive(Default)]
enum Detail {
    #[default]
    Loading,
    Ready(Box<Prepared>),
    Failed(PathBuf, String),
}

impl Detail {
    fn path(&self) -> Option<&Path> {
        match self {
            Self::Loading => None,
            Self::Ready(prepared) => Some(&prepared.patch.path),
            Self::Failed(path, _) => Some(path),
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum SortMenu {
    #[default]
    Closed,
    Open,
}

#[derive(Default)]
pub(crate) struct Model {
    patches: Option<Result<Vec<FilePatch>, String>>,
    rows: Vec<ListRow>,
    row_version: u64,
    total: LineCount,
    paths_only: bool,
    selected_index: usize,
    selected: Option<PathBuf>,
    detail: Detail,
    folded: bool,
    browsing: bool,
    arrangement: FileArrangement,
    folded_folders: HashSet<PathBuf>,
    sort_menu: SortMenu,
    project: Option<PathBuf>,
}

// Only navigation state crosses session boundaries. Files and hunks must come
// from the next index, including when a refresh reorders the paths.
pub(super) struct Selection {
    path: Option<PathBuf>,
    folded: bool,
    browsing: bool,
    folded_folders: HashSet<PathBuf>,
}

pub(crate) struct PreparedDetail(Box<Prepared>);

impl From<FilePatch> for PreparedDetail {
    fn from(file: FilePatch) -> Self {
        Self(Box::new(Prepared::from(file)))
    }
}

impl Model {
    #[cfg(debug_assertions)]
    pub(super) fn sample(view: krad_store::FileView) -> Self {
        let files = krad_domain::parse_patch(SAMPLE);
        let mut model = Self::from_paths(files.clone(), files.first().map(|f| f.path.clone()));
        model.project = Some(PathBuf::new());
        model.arrange(FileArrangement {
            view,
            ..FileArrangement::default()
        });
        if let Some(file) = files.into_iter().next() {
            let path = file.path.clone();
            model.install_detail(&path, Ok(PreparedDetail::from(file)));
        }
        model
    }

    pub(super) fn selection(&self) -> Selection {
        Selection {
            path: self
                .selected_path()
                .map(Path::to_owned)
                .or_else(|| self.selected.clone()),
            folded: self.folded,
            browsing: self.browsing,
            folded_folders: self.folded_folders.clone(),
        }
    }

    pub(super) fn restore(selection: Selection) -> Self {
        Self {
            selected: selection.path,
            folded: selection.folded,
            browsing: selection.browsing,
            folded_folders: selection.folded_folders,
            paths_only: true,
            ..Self::default()
        }
    }

    pub(super) fn from_paths(files: Vec<FilePatch>, selected: Option<PathBuf>) -> Self {
        let mut model = Self {
            selected,
            paths_only: true,
            ..Self::default()
        };
        model.set_patches(Ok(files));
        model
    }

    pub(super) fn requested_path(&self) -> Option<&Path> {
        if self.folded || !matches!(self.detail, Detail::Loading) {
            None
        } else {
            self.selected_path()
        }
    }

    pub(crate) fn set_patches(&mut self, result: Result<Vec<FilePatch>, String>) {
        self.total = LineCount::default();
        self.rows.clear();
        if let Ok(files) = &result {
            for file in files {
                self.total = self.total + file.line_count();
            }
            if self
                .selected
                .as_ref()
                .is_some_and(|path| !files.iter().any(|file| file.path == *path))
            {
                self.selected = None;
                self.folded = false;
            }
        }
        self.selected_index = self
            .selected
            .as_ref()
            .and_then(|path| result.as_ref().ok()?.iter().position(|f| f.path == *path))
            .unwrap_or_default();
        self.patches = Some(result);
        self.list();
        if self.detail.path() != self.selected_path() {
            self.loading_detail();
        }
    }

    fn list(&mut self) {
        self.rows = listing::list_rows(self.files(), self.arrangement, &self.folded_folders);
        let mut version = DefaultHasher::new();
        self.rows.hash(&mut version);
        self.row_version = version.finish();
    }

    pub(super) const fn arrangement(&self) -> FileArrangement {
        self.arrangement
    }

    pub(super) fn arrange(&mut self, arrangement: FileArrangement) {
        self.arrangement = arrangement;
        self.list();
    }

    fn toggle_folder(&mut self, path: &Path) {
        if !self.folded_folders.remove(path) {
            self.folded_folders.insert(path.to_owned());
        }
        self.list();
    }

    fn has_open_folder(&self) -> bool {
        self.rows
            .iter()
            .any(|row| matches!(row, ListRow::Folder { is_open: true, .. }))
    }

    fn toggle_all_folders(&mut self) {
        self.folded_folders = if self.has_open_folder() {
            listing::folders(self.files())
        } else {
            HashSet::new()
        };
        self.list();
    }

    pub(super) fn replace(&mut self, listed: Self, project: Option<PathBuf>) {
        let arrangement = self.arrangement;
        let folded_folders = std::mem::take(&mut self.folded_folders);
        *self = Self {
            folded_folders,
            project,
            ..listed
        };
        self.arrange(arrangement);
    }

    pub(super) fn forget_project(&mut self) {
        self.project = None;
    }

    fn opens(&self, file: &FilePatch) -> bool {
        file.status != PatchStatus::Deleted
            && !matches!(file.body, PatchBody::Submodule)
            && self
                .project
                .as_ref()
                .is_some_and(|project| file.path.starts_with(project))
    }

    pub(crate) fn count(&self) -> Option<usize> {
        self.patches.as_ref()?.as_ref().ok().map(Vec::len)
    }

    fn files(&self) -> &[FilePatch] {
        match &self.patches {
            Some(Ok(files)) => files,
            _ => &[],
        }
    }

    pub(super) fn fingerprints(&self) -> Option<&[krad_domain::HunkFingerprint]> {
        let Detail::Ready(detail) = &self.detail else {
            return None;
        };
        (!detail.fingerprints.is_empty()).then_some(&detail.fingerprints)
    }

    pub(super) fn edit_target(&self) -> Option<(&Path, usize)> {
        let Detail::Ready(detail) = &self.detail else {
            return None;
        };
        let patch = &detail.patch;
        if patch.status == PatchStatus::Deleted || !matches!(patch.body, PatchBody::Text(_)) {
            return None;
        }
        let hunk = patch.hunks().first()?;
        let offset = hunk
            .lines
            .iter()
            .take_while(|line| line.kind == HunkLineKind::Context)
            .count();
        Some((&patch.path, hunk.new_start.saturating_add(offset).max(1)))
    }

    pub(crate) fn selected_path(&self) -> Option<&Path> {
        self.files()
            .get(self.selected_index)
            .map(|file| file.path.as_path())
    }

    #[cfg(test)]
    pub(crate) fn set_detail(&mut self, path: &Path, result: Result<FilePatch, String>) {
        self.install_detail(path, result.map(PreparedDetail::from));
    }

    pub(super) fn install_detail(&mut self, path: &Path, result: Result<PreparedDetail, String>) {
        if self.selected_path() != Some(path) {
            return;
        }
        self.detail = match result {
            Ok(PreparedDetail(data)) if data.patch.path == path => Detail::Ready(data),
            Ok(_) => return,
            Err(message) => Detail::Failed(path.to_owned(), message),
        };
    }

    pub(crate) fn loading_detail(&mut self) {
        self.detail = Detail::Loading;
    }

    fn select(&mut self, index: usize, path: PathBuf) {
        if self.files().get(index).is_none_or(|file| file.path != path) {
            return;
        }
        if self.selected_path() != Some(path.as_path()) {
            self.loading_detail();
        }
        self.selected_index = index;
        self.selected = Some(path);
        self.folded = false;
    }
}

fn scroll() -> El {
    col().min_h(0.).min_w(0.).scroll(ScrollSpec::default())
}

fn action(key: impl Into<String>, title: impl Into<String>) -> El {
    row()
        .key(key.into())
        .label(title.into())
        .role("button")
        .focusable(true)
        .center_y()
        .hover_fill(crate::ui::theme::wash().alpha(0.06))
}

fn status(file: &FilePatch) -> (&'static str, u32) {
    if matches!(file.body, PatchBody::Renamed { .. }) {
        return ("R", GOLD);
    }
    match file.status {
        PatchStatus::Added => ("A", GREEN),
        PatchStatus::Deleted => ("D", RED),
        PatchStatus::Modified => ("M", GOLD),
    }
}

fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn header(file: &FilePatch, count: LineCount, reviewed: bool, folded: bool, can_open: bool) -> El {
    let (symbol, color) = status(file);
    let mut bar = action(
        FOLD,
        if folded {
            "Expand diff"
        } else {
            "Collapse diff"
        },
    )
    .h(36.)
    .px(14.)
    .gap(8.)
    .on_press(|s: &mut State| {
        let model = active_mut(s);
        model.folded = !model.folded;
    })
    .child(label(if folded { "›" } else { symbol }, 13., color))
    .child(
        label(name(&file.path), 13., FG)
            .min_w(0.)
            .shrink()
            .truncate(),
    );
    if let Some(folder) = file.path.parent().filter(|p| !p.as_os_str().is_empty()) {
        bar = bar.child(
            label(format!("{}/", folder.display()), 13., DIM)
                .min_w(0.)
                .shrink()
                .truncate(),
        );
    }
    bar = bar.child(spacer());
    if reviewed {
        bar = bar.child(label("✓", 13., GREEN));
    }
    if count.added > 0 {
        bar = bar.child(mono(format!("+{}", count.added), 12., GREEN));
    }
    if count.removed > 0 {
        bar = bar.child(mono(format!("−{}", count.removed), 12., RED));
    }
    if can_open {
        bar = bar.child(
            button(OPEN_FILE)
                .press_on_return()
                .help(OPEN_FILE)
                .h(24.)
                .px(8.)
                .gap(6.)
                .child(icon(OPEN_ICON, 14., SOFT))
                .child(label("Open", 12., SOFT))
                .on_press(|s: &mut State| s.home.open_changed_file()),
        );
    }
    bar
}

fn gutter_width(hunks: &[Hunk]) -> f32 {
    let widest = hunks
        .iter()
        .flat_map(numbered)
        .map(|(number, _, _)| number)
        .max()
        .unwrap_or(1);
    let digits = widest.checked_ilog10().map_or(1, |log| log + 1);
    let numbers = f32::from(u8::try_from(digits).unwrap_or(u8::MAX)) * DIGIT_WIDTH;
    GUTTER_WIDTH.max(EDGE_WIDTH + numbers + GUTTER_PAD)
}

fn line(
    gutter: f32,
    number: usize,
    kind: HunkLineKind,
    value: &str,
    language: Language,
    mark: Option<Range<usize>>,
) -> El {
    let (background, number_color, edge, mark_bg) = match kind {
        HunkLineKind::Context => (PANEL, DIM, PANEL, None),
        HunkLineKind::Added => (ADDED_BG, GREEN, ADDED_EDGE, Some(ADDED_MARK)),
        HunkLineKind::Removed => (REMOVED_BG, RED, RED, Some(REMOVED_MARK)),
    };
    let mut spans = tokenize(value, language);
    if let (Some(range), Some(bg)) = (mark, mark_bg) {
        if range.start < range.end {
            spans.push(Span::new(range.start, range.end).bg(ink(bg), 0.));
        }
    }
    row()
        .min_h(ROW_HEIGHT)
        .fill(ink(background))
        .border_sides([0., 0., 0., EDGE_WIDTH], ink(edge))
        .child(
            mono(number.to_string(), DIFF_FONT, number_color)
                .w(gutter)
                .pt(1.)
                .pl(EDGE_WIDTH)
                .pr(GUTTER_PAD)
                .align(rune::Align::End),
        )
        .child(
            rich(value, spans)
                .font(TextStyle::new(DIFF_FONT, 400.).mono().lh(LINE_HEIGHT))
                .color(ink(FG))
                .pt(1.)
                .min_w(0.)
                .grow(1.)
                .wrap()
                .selectable(true),
        )
}

fn numbered(hunk: &Hunk) -> impl Iterator<Item = (usize, HunkLineKind, &str)> {
    let (mut old, mut new) = (hunk.old_start, hunk.new_start);
    hunk.lines.iter().map(move |line| {
        let number = if line.kind == HunkLineKind::Removed {
            old
        } else {
            new
        };
        old = old.saturating_add(usize::from(line.kind != HunkLineKind::Added));
        new = new.saturating_add(usize::from(line.kind != HunkLineKind::Removed));
        (number, line.kind, line.text.as_str())
    })
}

fn diff_key(at: usize) -> String {
    #[cfg(test)]
    tests::count_key();
    format!("session-diff-line-{at}")
}

fn diff_row(s: &State, at: usize) -> El {
    let Detail::Ready(prepared) = &active(s).detail else {
        return el().key(diff_key(at));
    };
    prepared_row(prepared, at)
}

impl PreparedDetail {
    pub(crate) fn pinned(self: &std::sync::Arc<Self>) -> El {
        if self.0.rows.is_empty() {
            return notice(describe(&self.0.patch.body));
        }
        let detail = std::sync::Arc::clone(self);
        let len = detail.0.rows.len();
        scroll().grow(1.).child(
            col()
                .key("session-pinned-lines")
                .w_full()
                .growth(GrowthSpec::default())
                .virtual_rows_version(len)
                .virtual_rows(
                    len,
                    ROW_HEIGHT,
                    |_: &State, at| diff_key(at).into(),
                    move |_: &State, at| prepared_row(&detail.0, at),
                ),
        )
    }
}

fn prepared_row(prepared: &Prepared, at: usize) -> El {
    match prepared.rows.get(at) {
        Some(DiffRow::Gap(gap)) => row()
            .key(diff_key(at))
            .mt(4.)
            .mb(4.)
            .h(GAP_HEIGHT)
            .pl(prepared.gutter)
            .center_y()
            .fill(ink(GAP_BG))
            .child(label(format!("{gap} unmodified lines"), 13., DIM)),
        Some(&DiffRow::Line {
            hunk,
            line: index,
            number,
            pair,
        }) => {
            let Some(block) = prepared.patch.hunks().get(hunk) else {
                return el().key(diff_key(at));
            };
            let Some(text) = block.lines.get(index) else {
                return el().key(diff_key(at));
            };
            let version = (block.fingerprint, index, number, prepared.gutter.to_bits());
            rune::memo(diff_key(at), version, || {
                #[cfg(test)]
                tests::count_highlight(at);
                line(
                    prepared.gutter,
                    number,
                    text.kind,
                    &text.text,
                    prepared.language,
                    prepared.mark(hunk, index, pair),
                )
            })
        }
        None => el().key(diff_key(at)),
    }
}

fn describe(body: &PatchBody) -> String {
    match body {
        PatchBody::Binary => "Binary file".into(),
        PatchBody::Submodule => "Submodule".into(),
        PatchBody::Renamed { from } => format!("Renamed from {}", from.display()),
        PatchBody::Text(_) => "No changed lines".into(),
    }
}

fn notice(message: impl Into<String>) -> El {
    label(message.into(), 13., SOFT)
        .key("session-diff-detail-status")
        .px(14.)
        .py(8.)
        .wrap()
}

fn diff(model: &Model, path: &Path) -> El {
    let body = scroll()
        .grow(1.)
        .key(format!("session-diff-body-{}", path.display()));
    match &model.detail {
        Detail::Ready(prepared) if prepared.rows.is_empty() => {
            body.child(notice(describe(&prepared.patch.body)))
        }
        Detail::Ready(prepared) => body.child(
            col()
                .key(DIFF_LIST_KEY)
                .w_full()
                .growth(GrowthSpec::default())
                .virtual_rows_version(prepared.rows.len())
                .virtual_rows(
                    prepared.rows.len(),
                    ROW_HEIGHT,
                    |_: &State, at| diff_key(at).into(),
                    diff_row,
                ),
        ),
        Detail::Failed(_, message) => body.child(notice(message.as_str())),
        Detail::Loading => body.child(notice("Loading diff…")),
    }
}

fn comment(item: &DiffComment) -> El {
    let quote = &item.quote;
    let mut head = row().gap(8.).center_y().child(
        label(
            format!("{}:{}", quote.anchor.path.display(), quote.span.first),
            13.,
            SOFT,
        )
        .grow(1.)
        .min_w(0.)
        .truncate(),
    );
    if item.state == AnchorState::Stale {
        head = head.child(label("Outdated", 12., GOLD));
    }
    let mut card = col()
        .key(format!("session-diff-comment-{}", item.id.0))
        .mx(10.)
        .my(6.)
        .radius(6.)
        .padding(10.)
        .fill(ink(RAISED))
        .child(head);
    let color = match quote.span.side {
        DiffSide::New => GREEN,
        DiffSide::Old => RED,
    };
    for text in &quote.excerpt {
        card = card.child(mono(text, DIFF_FONT, color).wrap().selectable(true));
    }
    card.child(label(&item.text, 13., FG).pt(4.).wrap().selectable(true))
}

pub(crate) fn view(
    model: &Model,
    changes: Option<&SessionChanges>,
    comments: &[DiffComment],
    width: f32,
) -> El {
    let selected = model.files().get(model.selected_index);
    let Some(selected) = selected else {
        let message = match &model.patches {
            Some(Ok(_)) => "No changed files",
            Some(Err(message)) => message.as_str(),
            None => "Reading Git changes…",
        };
        let mut list = scroll().grow(1.).child(
            label(message, 13., SOFT)
                .key("session-diff-status")
                .padding(14.)
                .wrap(),
        );
        for item in comments {
            list = list.child(comment(item));
        }
        return list;
    };
    let (shown, count, reviewed) = match &model.detail {
        Detail::Ready(prepared) => (
            &prepared.patch,
            prepared.count,
            changes.is_some_and(|data| data.is_reviewed(&prepared.fingerprints)),
        ),
        Detail::Loading | Detail::Failed(..) => (selected, selected.line_count(), false),
    };
    let can_open = model.opens(selected) && model.edit_target().is_some();
    let mut code = col().grow(1.).min_w(0.).min_h(0.).child(header(
        shown,
        count,
        reviewed,
        model.folded,
        can_open,
    ));
    if !model.folded {
        let mut body = diff(model, &selected.path);
        for item in comments
            .iter()
            .filter(|item| item.quote.anchor.path == selected.path)
        {
            body = body.child(comment(item));
        }
        code = code.child(body);
    }
    files::layout(model, width, code.key("session-diff-code"))
}

#[cfg(test)]
#[path = "../../../tests/flows/session_changes/suite.rs"]
mod tests;

fn active(s: &State) -> &Model {
    s.home
        .variants
        .diff
        .as_ref()
        .map_or(&s.home.detail.changes, |d| &d.comparison.changes)
}
fn active_mut(s: &mut State) -> &mut Model {
    s.home
        .variants
        .diff
        .as_mut()
        .map_or(&mut s.home.detail.changes, |d| &mut d.comparison.changes)
}
