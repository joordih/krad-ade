use super::{copy_icon, row, El, State, DIM};
use crate::ui::glyphs::{Glyph, Mark};
use rune::Tx;

const EDIT: Mark = Mark::new(Glyph::Edit, "M10.5 3 13 5.5 5.5 13H3v-2.5ZM9 4.5 11.5 7");
const FORK: Mark = Mark::new(Glyph::Fork, "M4.5 5.5v5M4.5 8.5h4q3 0 3-3M6 4a1.5 1.5 0 1 1-3 0 1.5 1.5 0 0 1 3 0ZM6 12a1.5 1.5 0 1 1-3 0 1.5 1.5 0 0 1 3 0ZM13 4a1.5 1.5 0 1 1-3 0 1.5 1.5 0 0 1 3 0Z");
pub(super) const EDIT_MESSAGE: &str = "Edit message";
pub(super) const FORK_CHAT: &str = "Fork from this message";
const SIZE: f32 = 28.;
const ICON: f32 = 16.;

fn action(key: String, title: &'static str, path: Mark) -> El {
    row()
        .key(key)
        .size(SIZE, SIZE)
        .center()
        .focusable(true)
        .role("button")
        .label(title)
        .help(title)
        .radius(6.)
        .hover_fill(crate::ui::theme::wash().alpha(0.06))
        .child(copy_icon(path, ICON, DIM))
}

pub(super) fn edit(index: usize) -> El {
    action(format!("edit-message-{index}"), EDIT_MESSAGE, EDIT)
        .on_press(move |s: &mut State, tx: &mut Tx| s.home.edit_message(index, tx))
}

pub(super) fn fork(index: usize) -> El {
    action(format!("fork-message-{index}"), FORK_CHAT, FORK)
        .on_press(move |s: &mut State, tx: &mut Tx| s.home.fork_chat(index, tx))
}
