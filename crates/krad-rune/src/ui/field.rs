use rune::{col, El, ScrollSpec};

pub(crate) const MAX_TEXT_HEIGHT: f32 = 160.;
pub(crate) const VIEWPORT: &str = "message-viewport";

pub(crate) fn growing(field: El, min_height: f32, top: f32) -> El {
    col()
        .key(VIEWPORT)
        .w_full()
        .shrink()
        .min_h(min_height)
        .max_h(MAX_TEXT_HEIGHT + top)
        .scroll(ScrollSpec::default())
        .child(field.wrap_anywhere().w_full().min_h(min_height).pt(top))
}
