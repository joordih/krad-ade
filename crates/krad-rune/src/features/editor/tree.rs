mod icons;
use super::{filename, Kind, Model};
use crate::{
    ui::widgets::{c, hair, label, mono, strip, ACTIVE, BODY, GREEN, MUTED, RED, SUB, WHITE},
    ui::Load,
    State,
};
pub(super) use icons::Icons;
use krad_domain::PatchStatus;
use rune::{col, el, icon, row, El, Icon, ScrollSpec};
use std::f32::consts::FRAC_PI_2;

const ROW_HEIGHT: f32 = 28.;
const HEADER_HEIGHT: f32 = 32.;
const INDENT: f32 = 14.;
const BASE_PAD_LEFT: f32 = 8.;
const CHEVRON_SLOT: f32 = 12.;
const CHEVRON_SIZE: f32 = 10.;
const BRANCH_SIZE: f32 = 14.;
const MODIFIED_GOLD: u32 = 0xfd_e2_80;

static REFRESH: Icon = Icon::svg(
    "editor-reload",
    r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"><path d="M3 8a5 5 0 1 0 1.5-3.5M3 2.5v3h3"/></svg>"#,
);

static BRANCH: Icon = Icon::svg(
    "live-editor-branch",
    r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><circle cx="5" cy="4" r="1.5"/><circle cx="5" cy="12" r="1.5"/><circle cx="11" cy="6" r="1.5"/><path d="M5 5.5v5M11 7.5c0 2-2 2.5-6 3"/></svg>"#,
);

pub(super) static CHEVRON: Icon = Icon::svg(
    "live-editor-chevron",
    r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6"><path d="m6 4 4 4-4 4"/></svg>"#,
);

const TREE_LIST_KEY: &str = "editor-tree";

fn node_key(index: usize) -> String {
    format!("editor-node-{index}")
}

pub(super) fn row_key(index: usize) -> String {
    format!("{TREE_LIST_KEY}/{}", node_key(index))
}

pub(super) fn status_badge(status: PatchStatus) -> (&'static str, u32) {
    match status {
        PatchStatus::Added => ("A", GREEN),
        PatchStatus::Modified => ("M", MODIFIED_GOLD),
        PatchStatus::Deleted => ("D", RED),
    }
}

fn header(m: &Model) -> El {
    let branch = m.branch_label();
    let mut bar = strip(8.)
        .key("project-path")
        .h(HEADER_HEIGHT)
        .px(8.)
        .child(icon(crate::ui::glyphs::Glyph::Branch.or(&BRANCH), BRANCH_SIZE).color(c(SUB)))
        .child(
            mono(&branch, 12.5, SUB)
                .grow(1.)
                .min_w(0.)
                .shrink()
                .truncate(),
        );
    if m.git_totals.added > 0 || m.git_totals.removed > 0 {
        bar = bar.child(
            strip(6.)
                .key("editor-git-totals")
                .child(mono(&format!("+{}", m.git_totals.added), 12., GREEN))
                .child(mono(&format!("−{}", m.git_totals.removed), 12., RED)),
        );
    }
    bar.child(
        crate::ui::button(
            super::RELOAD,
            crate::ui::glyphs::Glyph::Refresh.or(&REFRESH),
        )
        .role("button")
        .help(super::RELOAD)
        .on_press(|s: &mut State| s.home.reload_workspace()),
    )
    .child(
        crate::ui::button(
            "Find in files",
            crate::ui::glyphs::Glyph::Search.or(&crate::ui::SEARCH),
        )
        .role("button")
        .on_press(|s: &mut State, tx: &mut rune::Tx| s.home.editor.find_in_files(tx)),
    )
}

fn tree_row(s: &State, index: usize) -> El {
    let m = &s.home.editor;
    let Some(node) = m.tree.get(index) else {
        return el();
    };
    let selected = Some(node.path.as_path()) == m.selected_path();
    let mut item = strip(6.)
        .key(node_key(index))
        .label(filename(&node.path))
        .role("button")
        .focusable(true)
        .h(ROW_HEIGHT)
        .radius(6.)
        .pl(BASE_PAD_LEFT + INDENT * f32::from(node.depth))
        .pr(8.)
        .hover_fill(hair())
        .on_press(move |s: &mut State| s.home.editor.activate(index, &s.home.drafts))
        .on_secondary_press(move |s: &mut State, press, _: &mut rune::Tx| {
            let editor = &s.home.editor;
            let Some(node) = editor.tree.get(index) else {
                return;
            };
            let path = editor.project_root().join(&node.path);
            let is_folder = node.kind != Kind::File;
            s.home.open_file_menu(path, is_folder, (press.x, press.y));
        });
    if selected {
        item = item.fill(c(ACTIVE));
    }
    let leading = match node.kind {
        Kind::File => el().w(CHEVRON_SLOT),
        Kind::Closed | Kind::Open => {
            let angle = if node.kind == Kind::Open {
                FRAC_PI_2
            } else {
                0.
            };
            row().w(CHEVRON_SLOT).center().child(
                icon(
                    crate::ui::glyphs::Glyph::ChevronRight.or(&CHEVRON),
                    CHEVRON_SIZE,
                )
                .key(format!("editor-chev-{index}"))
                .rotate(angle)
                .frame_motion(crate::ui::motion::FOLD)
                .color(c(MUTED)),
            )
        }
    };
    let ink = if selected {
        WHITE
    } else if node.kind == Kind::File {
        SUB
    } else {
        BODY
    };
    let name = filename(&node.path);
    item = item
        .child(leading)
        .child(glyph(&s.home, &name, node.kind).key(format!("editor-icon-{index}")))
        .child(
            label(&name, 13., ink)
                .grow(1.)
                .min_w(0.)
                .shrink()
                .truncate(),
        );
    if node.kind == Kind::File {
        if let Some(&status) = m.git_statuses.get(&node.path) {
            let (mark, tone) = status_badge(status);
            item = item.child(label(mark, 12., tone));
        }
    }
    item
}

pub(super) fn view(m: &Model) -> El {
    let mut list = col().grow(1.).min_h(0.);
    if let Some(search) = &m.search {
        return list.child(super::search::view(search));
    }
    list = list.child(header(m));
    match &m.listing {
        Load::Failed(message) => list = list.child(label(message, 13., MUTED).wrap()),
        Load::Pending(_) => list = list.child(label("Loading files…", 13., MUTED)),
        _ if m.tree.is_empty() => list = list.child(label("No visible files", 13., MUTED)),
        _ => {}
    }
    list.child(
        col()
            .key("project-scroll")
            .grow(1.)
            .min_h(0.)
            .scroll(ScrollSpec::default())
            .child(
                col()
                    .key(TREE_LIST_KEY)
                    .w_full()
                    .growth(rune::GrowthSpec::default())
                    .virtual_rows_version(m.tree.len())
                    .virtual_rows(
                        m.tree.len(),
                        ROW_HEIGHT,
                        |_: &State, i| node_key(i).into(),
                        tree_row,
                    ),
            ),
    )
}

pub(super) fn glyph(home: &crate::shell::Model, name: &str, kind: Kind) -> El {
    home.editor.icons.view(name, kind, icon_palette(home))
}

pub(crate) fn icon_palette(home: &crate::shell::Model) -> krad_domain::IconPaletteId {
    home.settings_ref()
        .map_or_else(krad_domain::FileIconColors::default, |settings| {
            settings.applied().file_icon_colors
        })
        .palette(!crate::ui::theme::is_light())
}
