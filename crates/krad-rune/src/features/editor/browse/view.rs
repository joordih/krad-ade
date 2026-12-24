use super::{Browser, Kind, Node};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    features::{
        editor::{code, filename, tree},
        session::changed_files_width,
    },
    runtime::bridge::files::Project,
    ui::{
        motion,
        theme::wash,
        tokens::{icon, ink, label, DIM, FG, RAISED, SOFT},
        widgets::MUTED,
    },
    Page, State,
};
use rune::{col, el, row, El, GrowthSpec, ScrollSpec, Tx};
use std::{f32::consts::FRAC_PI_2, path::PathBuf};

const ROW_HEIGHT: f32 = 28.;
const BAR_HEIGHT: f32 = 32.;
const INDENT: f32 = 12.;
const ROW_PAD: f32 = 4.;
const CHEVRON_SLOT: f32 = 14.;
const CHEVRON_SIZE: f32 = 12.;
const CHEVRON: Mark = Mark::new(Glyph::ChevronRight, "M6 4l4 4-4 4");
const BACK_ICON: Mark = Mark::new(Glyph::ChevronLeft, "M10 3L5 8l5 5");
const DIVIDER: f32 = 1.;
const LIST_KEY: &str = "project-file-rows";
pub(super) const BACK: &str = "Browse project files";
pub(super) const OPEN: &str = "Open in Editor";
pub(super) const OPENING: &str = "Opening file…";
const LISTING: &str = "Loading files…";
const NO_FILES: &str = "No visible files";
const CHOOSE: &str = "Choose a file to read it here";
const EMPTY: &str = "Empty file";

pub(super) fn node_key(node: &Node) -> String {
    format!("project-file-{}", node.path.display())
}

fn message(text: &str) -> El {
    col()
        .key("project-files-message")
        .grow(1.)
        .min_w(0.)
        .min_h(0.)
        .px(12.)
        .center()
        .child(label(text, 13., DIM).wrap())
}

fn entry(s: &State, at: usize, is_compact: bool) -> El {
    let browser = &s.home.browser;
    let Some(node) = browser.rows.get(at) else {
        return el();
    };
    let is_selected = browser.selected.as_ref() == Some(&node.path);
    let is_folder = node.kind != Kind::File;
    let path = node.path.clone();
    let name = filename(&path);
    let chevron = is_folder.then(|| {
        icon(CHEVRON, CHEVRON_SIZE, SOFT)
            .key(format!("project-chevron-{}", path.display()))
            .rotate(if node.kind == Kind::Open {
                FRAC_PI_2
            } else {
                0.
            })
            .frame_motion(motion::FOLD)
    });
    let mut entry = row()
        .key(node_key(node))
        .label(path.display().to_string())
        .role("button")
        .focusable(true)
        .press_on_return()
        .h(ROW_HEIGHT)
        .radius(6.)
        .pl(ROW_PAD + INDENT * f32::from(node.depth))
        .pr(6.)
        .gap(4.)
        .center_y()
        .hover_fill(wash().alpha(0.06))
        .child(row().w(CHEVRON_SLOT).center().children(chevron))
        .child(
            tree::glyph(&s.home, &name, node.kind).key(format!("project-icon-{}", path.display())),
        )
        .child(
            label(name, 13., if is_selected { FG } else { SOFT })
                .grow(1.)
                .min_w(0.)
                .shrink()
                .truncate(),
        );
    if is_folder {
        return entry
            .expanded(node.kind == Kind::Open)
            .on_press(move |s: &mut State| s.home.browser.toggle(&path));
    }
    if let Some(&status) = browser.statuses.get(&path) {
        let (mark, tone) = tree::status_badge(status);
        entry = entry.child(label(mark, 12., tone));
    }
    if is_selected {
        entry = entry.fill(ink(RAISED));
    }
    entry.on_press(move |s: &mut State, tx: &mut Tx| {
        s.home.browser.select(path.clone());
        if is_compact {
            tx.focus(BACK, false);
        }
    })
}

fn list(browser: &Browser, is_compact: bool) -> El {
    if browser.rows.is_empty() {
        let is_listed = browser.folders.contains_key(&PathBuf::new());
        return message(match &browser.problem {
            Some(problem) => problem,
            None if is_listed => NO_FILES,
            None => LISTING,
        });
    }
    col()
        .key("project-files-scroll")
        .grow(1.)
        .min_h(0.)
        .min_w(0.)
        .px(8.)
        .py(4.)
        .scroll(ScrollSpec::default())
        .child(
            col()
                .key(LIST_KEY)
                .w_full()
                .growth(GrowthSpec::default())
                .virtual_rows_version(browser.version)
                .virtual_rows(
                    browser.rows.len(),
                    ROW_HEIGHT,
                    |s: &State, at| {
                        s.home
                            .browser
                            .rows
                            .get(at)
                            .map_or_else(|| at.to_string(), node_key)
                            .into()
                    },
                    move |s: &State, at| entry(s, at, is_compact),
                ),
        )
}

fn open_in_editor(project: Project, path: PathBuf) -> El {
    label(OPEN, 13., SOFT)
        .key("project-file-editor")
        .label(OPEN)
        .role("button")
        .focusable(true)
        .press_on_return()
        .px(8.)
        .py(4.)
        .radius(5.)
        .hover_fill(wash().alpha(0.08))
        .on_press(move |s: &mut State| {
            let home = &mut s.home;
            if !home
                .project_files()
                .is_some_and(|(active, _)| active == project)
            {
                return;
            }
            home.navigate(Page::Editor);
            home.editor
                .open_project_file(&project.root, path.clone(), &home.drafts);
        })
}

fn back() -> El {
    row()
        .key(BACK)
        .label(BACK)
        .help(BACK)
        .role("button")
        .focusable(true)
        .press_on_return()
        .size(24., 24.)
        .center()
        .radius(5.)
        .hover_fill(wash().alpha(0.08))
        .child(icon(BACK_ICON, 14., SOFT))
        .on_press(|s: &mut State| s.home.browser.is_browsing = true)
}

fn source(home: &crate::shell::Model) -> El {
    let editor = &home.editor;
    let lines = match home.browser.shown() {
        Ok([]) => return message(EMPTY),
        Ok(lines) => lines,
        Err(problem) => return message(problem),
    };
    let gutter = code::gutter_width(editor, lines.len());
    let path = home.browser.selected.as_deref().unwrap_or("".as_ref());
    col()
        .key(format!("project-source-{}", path.display()))
        .grow(1.)
        .min_w(0.)
        .min_h(0.)
        .scroll_xy()
        .child(
            col()
                .key("project-source-lines")
                .selection_group(true)
                .growth(GrowthSpec::default())
                .virtual_rows_version((lines.len(), editor.font_size))
                .virtual_rows(
                    lines.len(),
                    editor.line_height(),
                    |_: &State, at| at.to_string().into(),
                    move |s: &State, at| {
                        s.home
                            .browser
                            .shown()
                            .ok()
                            .and_then(|lines| lines.get(at))
                            .map_or_else(el, |line| {
                                code::source_row(&s.home.editor, line, at, MUTED, gutter, None)
                            })
                    },
                ),
        )
}

fn reader(home: &crate::shell::Model, project: &Project, is_compact: bool) -> El {
    let Some(path) = &home.browser.selected else {
        return message(CHOOSE);
    };
    let bar = row()
        .h(BAR_HEIGHT)
        .px(8.)
        .gap(6.)
        .center_y()
        .children(is_compact.then(back))
        .child(super::super::file_icon(home, path).key("project-file-icon"))
        .child(
            label(path.display().to_string(), 13., SOFT)
                .key("project-file-path")
                .help(path.display().to_string())
                .grow(1.)
                .min_w(0.)
                .truncate_fade(),
        )
        .child(open_in_editor(project.clone(), path.clone()));
    col()
        .key("project-file-reader")
        .grow(1.)
        .min_w(0.)
        .min_h(0.)
        .child(bar)
        .child(source(home))
}

pub(crate) fn view(home: &crate::shell::Model, width: f32) -> El {
    let browser = &home.browser;
    let frame = row()
        .key("project-files-content")
        .grow(1.)
        .min_w(0.)
        .min_h(0.);
    let Some((project, _)) = home.project_files() else {
        return frame.child(message(home.remote_editor_status()));
    };
    if browser.scope.as_ref().map(|(shown, _)| shown) != Some(&project) {
        return frame.child(message(LISTING));
    }
    let Some(list_width) = changed_files_width(width) else {
        let is_reading = browser.selected.is_some() && !browser.is_browsing;
        return frame.child(if is_reading {
            reader(home, &project, true)
        } else {
            list(browser, true)
        });
    };
    frame
        .child(
            col()
                .key("project-files-list")
                .w(list_width)
                .min_w(list_width)
                .min_h(0.)
                .child(list(browser, false)),
        )
        .child(
            el().key("project-files-divider")
                .w(DIVIDER)
                .fill(wash().alpha(0.08)),
        )
        .child(reader(home, &project, false))
}
