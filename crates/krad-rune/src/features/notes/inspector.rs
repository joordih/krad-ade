pub(super) mod graph;
mod rows;
mod sources;
use rows::rows;

use super::{
    caption, col, font, navigation, open, panel, row, scroll, small, El, Inspector, Model, State,
    VaultNote, FG, MUTED, NOTE_ROW, SUB,
};
use rune::el;

pub(super) const INSPECTOR_WIDTH: f32 = 320.;
const CARD_HEIGHT: f32 = 58.;
const TAB_WIDTH: f32 = 98.;
const TABS: &str = "Note inspector";
const BACKLINKS: &str = "Backlinks";
const OUTLINE: &str = "Outline";
const GRAPH: &str = "Graph";
const MODES: [(&str, Inspector); 3] = [
    (BACKLINKS, Inspector::Backlinks),
    (OUTLINE, Inspector::Outline),
    (GRAPH, Inspector::Graph),
];

pub(super) use graph::Graph;

fn heading_row(model: &Model, index: usize) -> Option<El> {
    let location = model.selected?;
    let heading = model.headings.get(index)?;
    let note = model.vault.notes().get(location.note)?;
    let line = (heading.level != 1 || heading.text != note.title).then_some(heading.line);
    Some(navigation::outline_item(
        row()
            .key(format!("outline-{}", heading.line))
            .h(NOTE_ROW)
            .center_y()
            .pl(6. + 14. * f32::from(heading.level.saturating_sub(1)))
            .child(
                caption(&heading.text, 13., SUB)
                    .min_w(0.)
                    .shrink()
                    .truncate()
                    .help(heading.text.clone()),
            ),
        location.note,
        line,
    ))
}

fn backlink_row(model: &Model, occurrence: usize) -> Option<El> {
    let link = model.backlinks.get()?.get(occurrence)?;
    let i = model.vault.position(&link.from)?;
    let from = &model.vault.notes()[i];
    let card = col()
        .key(format!("backlink-{i}-{}-{occurrence}", link.line))
        .py(10.)
        .px(6.)
        .gap(2.)
        .child(caption(&from.title, 13., FG).font(font(13., 500.)))
        .child(
            caption(&link.text, 12.5, MUTED)
                .font(font(12.5, 400.).lh(18.))
                .w_full()
                .wrap(),
        );
    Some(
        col()
            .w_full()
            .child(open(card, i))
            .child(el().h(1.).fill(crate::ui::theme::wash().alpha(0.04))),
    )
}

fn outline_row(model: &Model, index: usize) -> Option<El> {
    if index < model.headings.len() {
        return heading_row(model, index);
    }
    let offset = index - model.headings.len();
    if offset == 0 {
        return Some(caption("Sources", 12.5, MUTED).mt(14.));
    }
    sources::item(model, offset - 1)
}

fn outline(model: &Model, mut list: El) -> El {
    let headings = model.headings.len();
    let sources = model.provenance.sources.len();
    if headings == 0 {
        list = list.child(small("No headings"));
    }
    let count = headings + sources + usize::from(sources > 0);
    if count == 0 {
        return list;
    }
    let height = if sources > headings {
        sources::HEIGHT
    } else {
        NOTE_ROW
    };
    list.child(rows("outline-rows", count, height, outline_row))
}

pub(super) fn view(model: &Model, note: &VaultNote, reduced: bool) -> El {
    let mut tabs = crate::ui::graph::tabs(model.inspector as usize)
        .label(TABS)
        .role("tablist")
        .focus_group()
        .no_focus_follows();
    for (name, mode) in MODES {
        let active = model.inspector == mode;
        if active {
            tabs = tabs.focus_group_active(name);
        }
        let tab = row()
            .key(name)
            .label(name)
            .role("tab")
            .checked(active)
            .size(TAB_WIDTH, NOTE_ROW)
            .radius(6.)
            .center()
            .focusable(true)
            .on_press(move |s: &mut State| {
                if let Some(model) = s.home.notes_mut() {
                    model.inspector = mode;
                }
            });
        tabs = tabs.child(tab.child(caption(name, 13., if active { FG } else { SUB })));
    }
    let mut list = scroll().px(14.).role("list").focus_group();
    match model.inspector {
        Inspector::Backlinks => {
            list = list.label(BACKLINKS);
            let count = model.backlinks().len();
            list = list.child(if count == 0 {
                small("No backlinks")
            } else {
                rows("incoming-rows", count, CARD_HEIGHT, backlink_row)
            });
        }
        Inspector::Outline => list = outline(model, list.label(OUTLINE)),
        Inspector::Graph => list = graph::view(model, note, reduced),
    }
    panel()
        .key("notes-inspector")
        .w(model.inspector_width())
        .child(tabs.key("inspector-tabs"))
        .child(super::transitions::face(
            super::Face::Inspector(model.inspector),
            reduced,
            list.key(format!("inspector-{:?}-{}", model.inspector, note.path)),
        ))
}

#[cfg(test)]
mod tests;
