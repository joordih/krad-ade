use super::{active_mut, Model, SortMenu, FG, SOFT};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    ui::theme::wash,
    ui::tokens::{button, icon, ink, label},
    State,
};
use krad_store::{FileArrangement, FileSort, FileView};
use rune::{col, row, Color, El, Shadow, Tx};

const CONTROL: f32 = 24.;
const ICON: f32 = 14.;
const MENU_WIDTH: f32 = 168.;
const MENU_ROW: f32 = 32.;
const MENU_FILL: u32 = 0x1c_1c1c;
pub(super) const AS_LIST: &str = "Show as list";
pub(super) const AS_TREE: &str = "Show as tree";
pub(super) const FOLD_ALL: &str = "Collapse all folders";
pub(super) const UNFOLD_ALL: &str = "Expand all folders";
pub(super) const SORT: &str = "Sort files";
const LIST_ICON: Mark = Mark::new(
    Glyph::List,
    "M5.5 4H14M5.5 8H14M5.5 12H14M2 4h.5M2 8h.5M2 12h.5",
);
const TREE_ICON: Mark = Mark::new(Glyph::Tree, "M2 3h5M5 3v9.5h3M5 7.75h3M10 7.75h4M10 12.5h4");
const FOLD_ICON: Mark = Mark::new(Glyph::Collapse, "M5 2l3 3 3-3M5 14l3-3 3 3M2.5 8h11");
const UNFOLD_ICON: Mark = Mark::new(Glyph::Expand, "M5 5l3-3 3 3M5 11l3 3 3-3M2.5 8h11");
const SORT_ICON: Mark = Mark::new(
    Glyph::Sort,
    "M5 3v10M2.5 10.5 5 13l2.5-2.5M11 13V3M8.5 5.5 11 3l2.5 2.5",
);
const CHECK: Mark = Mark::new(Glyph::Check, "m4 8.5 2.5 2.5L12 5.5");
const SORTS: [FileSort; 4] = [
    FileSort::Name,
    FileSort::NameReversed,
    FileSort::Status,
    FileSort::Kind,
];

pub(super) const fn title(sort: FileSort) -> &'static str {
    match sort {
        FileSort::Name => "Name, A to Z",
        FileSort::NameReversed => "Name, Z to A",
        FileSort::Status => "Status",
        FileSort::Kind => "File type",
    }
}

fn control(name: &'static str, path: Mark) -> El {
    button(name)
        .press_on_return()
        .help(name)
        .size(CONTROL, CONTROL)
        .child(icon(path, ICON, SOFT))
}

fn close(s: &mut State, tx: &mut Tx) {
    active_mut(s).sort_menu = SortMenu::Closed;
    tx.focus(SORT, false);
}

fn choice(sort: FileSort, current: FileSort) -> El {
    let is_current = sort == current;
    row()
        .key(title(sort))
        .label(title(sort))
        .role("menuitemradio")
        .checked(is_current)
        .focusable(true)
        .press_on_return()
        .h(MENU_ROW)
        .px(10.)
        .gap(8.)
        .radius(6.)
        .center_y()
        .hover_fill(wash().alpha(0.06))
        .child(label(title(sort), 13., FG).grow(1.).min_w(0.).truncate())
        .children(is_current.then(|| icon(CHECK, ICON, FG)))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            let model = active_mut(s);
            model.arrange(FileArrangement {
                sort,
                ..model.arrangement
            });
            close(s, tx);
        })
}

fn menu(current: FileSort) -> El {
    col()
        .key("sort-files-menu")
        .role("menu")
        .label(SORT)
        .focus_group()
        .anchored_fit(SORT, rune::Side::Bottom, rune::Align::Start, 6.)
        .w(MENU_WIDTH)
        .padding(5.)
        .radius(10.)
        .fill(ink(MENU_FILL))
        .border(1., wash().alpha(0.1))
        .hit()
        .box_shadow(Shadow {
            y: 16.,
            blur: 48.,
            spread: -6.,
            color: Color::BLACK.alpha(0.60),
            ..Shadow::default()
        })
        .children(SORTS.map(|sort| choice(sort, current)))
        .modal_tx(true, close)
}

pub(super) fn controls(model: &Model) -> Vec<El> {
    let FileArrangement { view, sort } = model.arrangement;
    let is_tree = view == FileView::Tree;
    let mut controls = Vec::new();
    if is_tree {
        let (name, path) = if model.has_open_folder() {
            (FOLD_ALL, FOLD_ICON)
        } else {
            (UNFOLD_ALL, UNFOLD_ICON)
        };
        controls
            .push(control(name, path).on_press(|s: &mut State| active_mut(s).toggle_all_folders()));
    }
    let (name, path, other) = if is_tree {
        (AS_LIST, LIST_ICON, FileView::List)
    } else {
        (AS_TREE, TREE_ICON, FileView::Tree)
    };
    controls.push(control(name, path).on_press(move |s: &mut State| {
        active_mut(s).arrange(FileArrangement { view: other, sort });
    }));
    controls.push(
        control(SORT, SORT_ICON)
            .expanded(model.sort_menu == SortMenu::Open)
            .on_press(|s: &mut State, tx: &mut Tx| {
                let model = active_mut(s);
                model.sort_menu = SortMenu::Open;
                tx.focus(title(model.arrangement.sort), false);
            }),
    );
    if model.sort_menu == SortMenu::Open {
        controls.push(menu(sort));
    }
    controls
}
