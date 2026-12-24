use super::{
    action, name, scroll, status, toolbar, ListRow, Model, DIM, FG, GREEN, LIST_ROW_HEIGHT, RAISED,
    RED, SOFT,
};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    ui::motion,
    ui::theme::wash,
    ui::tokens::{icon, ink, label, mono},
    State,
};
use krad_domain::FilePatch;
use krad_store::FileView;
use rune::{col, el, row, spacer, El, GrowthSpec, Tx};
use std::{
    f32::consts::FRAC_PI_2,
    path::{Path, PathBuf},
};

const LIST_WIDTH: f32 = 199.;
const LIST_MAX: f32 = 248.;
const LIST_SHARE: f32 = 0.4;
const DIVIDER: f32 = 1.;
const MIN_CODE: f32 = 320.;
const FILES_LIST_KEY: &str = "session-diff-file-rows";
pub(super) const BROWSE: &str = "Browse changed files";
const OPEN: Mark = Mark::new(Glyph::ChevronUp, "M3 10l5-5 5 5");
const CLOSED: Mark = Mark::new(Glyph::ChevronDown, "M3 6l5 5 5-5");
const ROWS: usize = 8;
const ROW_PAD: f32 = 4.;
const INDENT: f32 = 12.;
const CHEVRON_SLOT: f32 = 18.;
const CHEVRON_SIZE: f32 = 12.;
const CHEVRON: Mark = Mark::new(Glyph::ChevronRight, "M6 4l4 4-4 4");

const FOLDER_SHRINK: f32 = 1000.;

pub(super) fn entry_key(index: usize) -> String {
    format!("session-diff-file-{index}")
}

fn folder_key(path: &Path) -> String {
    format!("session-diff-folder-{}", path.display())
}

fn missing_key(row: usize) -> String {
    format!("session-diff-missing-{row}")
}

fn inset(depth: u8) -> f32 {
    ROW_PAD + INDENT * f32::from(depth)
}

fn list_key(model: &Model, at: usize) -> String {
    #[cfg(test)]
    super::tests::count_key();
    match model.rows.get(at) {
        Some(ListRow::File { index, .. }) => entry_key(*index),
        Some(ListRow::Folder { path, .. }) => folder_key(path),
        None => missing_key(at),
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Entry {
    index: usize,
    depth: u8,
    view: FileView,
    is_active: bool,
    can_open: bool,
    is_compact: bool,
}

fn open_control(path: PathBuf, index: usize) -> El {
    el().key(format!("open-changed-{index}"))
        .role("button")
        .label(format!("Open {} in editor", name(&path)))
        .help(super::OPEN_FILE)
        .size(20., 20.)
        .center()
        .radius(4.)
        .hover_fill(wash().alpha(0.1))
        .child(icon(super::OPEN_ICON, 12., SOFT))
        .on_press(move |s: &mut State| s.home.open_changed_path(&path))
}

fn entry(home: &crate::shell::Model, file: &FilePatch, at: Entry) -> El {
    let index = at.index;
    #[cfg(test)]
    super::tests::count_entry(index);
    let (symbol, color) = status(file);
    let path = file.path.clone();
    let is_tree = at.view == FileView::Tree;
    let chevron = if is_tree { CHEVRON_SLOT } else { 0. };
    let mut entry = action(entry_key(index), path.display().to_string())
        .help(path.display().to_string())
        .h(LIST_ROW_HEIGHT)
        .radius(6.)
        .pl(inset(at.depth) + chevron)
        .pr(6.)
        .gap(4.)
        .child(
            crate::features::editor::file_icon(home, &path).key(format!("diff-file-icon-{index}")),
        )
        .child(
            label(name(&path), 13., if at.is_active { FG } else { SOFT })
                .min_w(0.)
                .shrink()
                .truncate(),
        );
    let folder = path
        .parent()
        .filter(|folder| !is_tree && !folder.as_os_str().is_empty());
    if let Some(folder) = folder {
        entry = entry.child(
            label(folder.display().to_string(), 12., DIM)
                .min_w(0.)
                .shrink_by(FOLDER_SHRINK)
                .truncate(),
        );
    }
    entry = entry.child(spacer());
    if at.is_active && at.can_open {
        entry = entry.child(open_control(path.clone(), index));
    }
    let is_compact = at.is_compact;
    let entry = entry
        .child(label(symbol, 12., color))
        .press_on_return()
        .on_press(move |s: &mut State, tx: &mut Tx| {
            let model = super::active_mut(s);
            model.select(index, path.clone());
            model.browsing = false;
            if is_compact {
                tx.focus(BROWSE, true);
            }
        });
    if at.is_active {
        entry.fill(ink(RAISED))
    } else {
        entry
    }
}

fn folder(home: &crate::shell::Model, row: &ListRow) -> El {
    let ListRow::Folder {
        path,
        name,
        depth,
        files,
        is_open,
    } = row
    else {
        return el();
    };
    let is_open = *is_open;
    let glyph = if is_open {
        crate::features::editor::open_folder_icon(home, path)
    } else {
        crate::features::editor::closed_folder_icon(home, path)
    };
    let chevron = icon(CHEVRON, CHEVRON_SIZE, SOFT)
        .key(format!("diff-chevron-{}", path.display()))
        .rotate(if is_open { FRAC_PI_2 } else { 0. })
        .frame_motion(motion::FOLD);
    let target = path.clone();
    let mut item = action(folder_key(path), path.display().to_string())
        .expanded(is_open)
        .press_on_return()
        .h(LIST_ROW_HEIGHT)
        .radius(6.)
        .pl(inset(*depth))
        .pr(6.)
        .gap(4.)
        .child(row_slot(CHEVRON_SLOT - 4.).child(chevron))
        .child(glyph.key(format!("diff-folder-icon-{}", path.display())))
        .child(
            label(name.clone(), 13., SOFT)
                .grow(1.)
                .min_w(0.)
                .shrink()
                .truncate(),
        )
        .on_press(move |s: &mut State| super::active_mut(s).toggle_folder(&target));
    if !is_open {
        item = item.child(label(files.to_string(), 12., DIM));
    }
    item
}

fn row_slot(width: f32) -> El {
    row().w(width).center()
}

fn list_row(s: &State, at: usize, is_compact: bool) -> El {
    let model = super::active(s);
    let palette = crate::features::editor::icon_palette(&s.home);
    match model.rows.get(at) {
        Some(row @ ListRow::Folder { path, .. }) => {
            rune::memo(folder_key(path), (row, palette), || folder(&s.home, row))
        }
        Some(&ListRow::File { index, depth }) => match model.files().get(index) {
            Some(file) => {
                let place = Entry {
                    index,
                    depth,
                    view: model.arrangement.view,
                    is_active: model.selected_index == index,
                    can_open: model.opens(file),
                    is_compact,
                };
                let version = (
                    &file.path,
                    status(file),
                    (depth, place.view as u8),
                    (place.is_active, place.can_open, is_compact),
                    palette,
                );
                rune::memo(entry_key(index), version, || entry(&s.home, file, place))
            }
            None => el().key(missing_key(at)),
        },
        None => el().key(missing_key(at)),
    }
}

fn rows(model: &Model, compact: bool) -> El {
    scroll().key("session-diff-files-scroll").grow(1.).child(
        col()
            .key(FILES_LIST_KEY)
            .w_full()
            .growth(GrowthSpec::default())
            .virtual_rows_version(model.row_version)
            .virtual_rows(
                model.rows.len(),
                LIST_ROW_HEIGHT,
                |s: &State, at| list_key(super::active(s), at).into(),
                move |s: &State, at| list_row(s, at, compact),
            ),
    )
}

fn sidebar(model: &Model, width: f32) -> El {
    col()
        .key("session-diff-files")
        .w(width)
        .min_w(width)
        .min_h(0.)
        .px(8.)
        .py(4.)
        .child(
            row()
                .h(LIST_ROW_HEIGHT)
                .pl(6.)
                .center_y()
                .child(
                    label("Git changes", 13., SOFT)
                        .shrink()
                        .min_w(0.)
                        .truncate(),
                )
                .child(spacer())
                .children(
                    (!model.paths_only)
                        .then(|| mono(format!("+{} ", model.total.added), 12., GREEN)),
                )
                .children(
                    (!model.paths_only)
                        .then(|| mono(format!("−{}", model.total.removed), 12., RED)),
                )
                .children(toolbar::controls(model)),
        )
        .child(rows(model, false))
}

fn compact(model: &Model, code: El) -> El {
    let mut panel = col().grow(1.).min_h(0.).min_w(0.);
    if model.files().len() > 1 {
        let arrow = if model.browsing { OPEN } else { CLOSED };
        let toggle = action(BROWSE, BROWSE)
            .expanded(model.browsing)
            .press_on_return()
            .h(32.)
            .mx(8.)
            .px(6.)
            .gap(6.)
            .radius(6.)
            .child(icon(
                Mark::new(Glyph::Folder, "M1 4h5l2 2h7v7H1Z"),
                16.,
                SOFT,
            ))
            .child(label("Browse files", 13., SOFT))
            .child(spacer())
            .child(icon(arrow, 14., SOFT))
            .on_press(|s: &mut State| {
                let model = super::active_mut(s);
                model.browsing = !model.browsing;
            });
        panel = panel.child(toggle);
        if model.browsing {
            let height = (0..model.rows.len().min(ROWS)).fold(0., |h, _| h + LIST_ROW_HEIGHT);
            panel = panel.child(
                row()
                    .h(LIST_ROW_HEIGHT)
                    .px(8.)
                    .center_y()
                    .child(spacer())
                    .children(toolbar::controls(model)),
            );
            panel = panel.child(
                col()
                    .key("session-diff-files")
                    .h(height)
                    .min_h(0.)
                    .shrink()
                    .px(8.)
                    .child(rows(model, true)),
            );
        }
    }
    panel.child(code)
}

pub(crate) fn list_width(width: f32) -> Option<f32> {
    let room = width - DIVIDER - MIN_CODE;
    (room >= LIST_WIDTH).then(|| (width * LIST_SHARE).min(room).clamp(LIST_WIDTH, LIST_MAX))
}

pub(super) fn layout(model: &Model, width: f32, code: El) -> El {
    let Some(list) = list_width(width) else {
        return compact(model, code);
    };
    row()
        .grow(1.)
        .min_h(0.)
        .child(sidebar(model, list))
        .child(
            el().key("session-diff-divider")
                .w(DIVIDER)
                .fill(crate::ui::theme::wash().alpha(0.08)),
        )
        .child(code)
}
