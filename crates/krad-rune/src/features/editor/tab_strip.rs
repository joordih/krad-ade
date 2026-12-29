use super::{filename, languages, tabs::has_draft, Model};
use crate::{
    features::drafts,
    ui::island,
    ui::widgets::{c, dot, font, hair, label, selection, strip, MUTED, SUB, WHITE},
    State,
};
use rune::{icon, row, El, Icon, Key, KeyEvent, Tx};

const TAB_BAR_HEIGHT: f32 = 44.;
const TAB_WIDTH: f32 = 150.;
const TAB_HEIGHT: f32 = 30.;
const TAB_GAP: f32 = 4.;
const TAB_PAD_X: f32 = 8.;
const TAB_PILL_Y: f32 = 7.;
const RING_WIDTH: f32 = 1.;
const RING_ALPHA: f32 = 0.32;
const CLOSE_BOX: f32 = 20.;
const CLOSE_ICON: f32 = 10.;

static CLOSE: Icon = Icon::svg(
    "live-editor-close",
    r#"<svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3"><path d="m2.5 2.5 7 7m0-7-7 7"/></svg>"#,
);

pub(super) fn reveal_tab(index: usize, tx: &mut Tx) {
    tx.scroll_into_view_in("file-tabs", format!("editor-tab-slot-{index}"));
}

fn focus_tab(index: usize, ring: bool, tx: &mut Tx) {
    tx.focus(format!("editor-tab-{index}"), ring);
    reveal_tab(index, tx);
}

fn tab_key(index: usize, count: usize, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.mods != rune::Mods::default() || count == 0 {
        return false;
    }
    let next = match event.key {
        Key::Left => (index + count - 1) % count,
        Key::Right => (index + 1) % count,
        Key::Home => 0,
        Key::End => count - 1,
        _ => return false,
    };
    focus_tab(next, true, tx);
    true
}

fn close_button(index: usize, active: bool, dirty: bool) -> El {
    row()
        .key(format!("editor-tab-close-{index}"))
        .label(if dirty {
            "Close tab, draft kept"
        } else {
            "Close tab"
        })
        .role("button")
        .focusable(true)
        .tab_index(if active { 0 } else { -1 })
        .size(CLOSE_BOX, CLOSE_BOX)
        .mr(4.)
        .center()
        .radius(4.)
        .hover_fill(hair())
        .child(icon(crate::ui::glyphs::Glyph::Close.or(&CLOSE), CLOSE_ICON).color(c(MUTED)))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.home.editor.close_tab(index);
            if active {
                if let Some(selected) = s.home.editor.selected {
                    focus_tab(selected, tx.focus_visible(), tx);
                }
            }
        })
}

fn file_tab(m: &Model, edits: &drafts::Model, index: usize) -> Option<El> {
    let tab = m.tabs.get(index)?;
    let path = &tab.path;
    let active = m.selected == Some(index);
    let dirty = has_draft(edits, path);
    let preview = tab.preview && !dirty;
    let name = filename(path);
    let order = if active { 0 } else { -1 };
    let mut title = label(&name, 13., if active { WHITE } else { SUB });
    if preview {
        title = title.font(font(13., 400.).italic());
    }
    let mut trigger = strip(6.)
        .key(format!("editor-tab-{index}"))
        .label(if preview {
            format!("{name}, preview")
        } else {
            name.clone()
        })
        .role("tab")
        .checked(active)
        .press_on_return()
        .tab_index(order)
        .on_key(move |s: &mut State, event: &KeyEvent, tx: &mut Tx| {
            tab_key(index, s.home.editor.tabs.len(), event, tx)
        })
        .focusable(true)
        .no_focus_ring()
        .grow(1.)
        .min_w(0.)
        .h_full()
        .pl(10.)
        .pr(4.)
        .on_press(move |s: &mut State| s.home.editor.press_tab(index));
    if let Some((ext, tone)) = languages::badge(path) {
        trigger = trigger.child(crate::ui::widgets::tab_extension(&ext, tone, preview));
    }
    trigger = trigger.child(title.grow(1.).min_w(0.).shrink().truncate());
    if dirty {
        trigger = trigger.child(dot(SUB).key(format!("editor-tab-dirty-{index}")));
    }
    let mut slot = strip(0.)
        .key(format!("editor-tab-slot-{index}"))
        .size(TAB_WIDTH, TAB_HEIGHT)
        .radius(island::RADIUS)
        .focus_ring_for(
            format!("editor-tab-{index}"),
            RING_WIDTH,
            0.,
            crate::ui::theme::wash().alpha(RING_ALPHA),
        )
        .child(trigger)
        .child(close_button(index, active, dirty));
    if !active {
        slot = slot.hover_fill(hair());
    }
    Some(slot)
}

pub(crate) fn view(m: &Model, edits: &drafts::Model, room: f32) -> Option<El> {
    if m.tabs.is_empty() {
        return None;
    }
    let mut inner = row()
        .center_y()
        .h(TAB_BAR_HEIGHT)
        .px(TAB_PAD_X)
        .gap(TAB_GAP);
    if let Some(selected) = m.selected {
        inner = inner.child(island::raised(selection(
            "editor-tab-pill",
            selected,
            [TAB_PAD_X, TAB_PILL_Y],
            [TAB_WIDTH + TAB_GAP, 0.],
            [TAB_WIDTH, TAB_HEIGHT],
        )));
    }
    for index in 0..m.tabs.len() {
        inner = inner.children(file_tab(m, edits, index));
    }
    Some(
        row()
            .key("file-tabs")
            .role("tablist")
            .label("Open files")
            .h(TAB_BAR_HEIGHT)
            .min_w(0.)
            .max_w(room.max(0.))
            .shrink()
            .scroll_x()
            .child(inner),
    )
}
