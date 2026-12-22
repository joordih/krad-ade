use rune::{canvas, row, text, Color, El, LineCap, Shape, Span, TextStyle};
use std::ops::Range;
pub(crate) const BG: u32 = 0x0008_0808;
pub(crate) const PANEL: u32 = 0x0016_1616;
pub(crate) const RAISED: u32 = 0x0024_2424;
pub(crate) const FG: u32 = 0x00fa_fafa;
pub(crate) const SOFT: u32 = 0x00ae_aeae;
pub(crate) const DIM: u32 = 0x0080_8080;
pub(crate) const WHITE: u32 = 0xfa_fa_fa;
pub(crate) const BODY: u32 = 0xdb_db_db;
pub(crate) const SUB: u32 = 0xae_ae_ae;
pub(crate) const MUTED: u32 = 0x80_80_80;
pub(crate) const FAINT: u32 = 0x5c_5c_5c;
pub(crate) const GREEN: u32 = 0x6b_d5_86;
pub(crate) const RED: u32 = 0xf1_74_71;
pub(crate) const GOLD: u32 = 0xf2_cf_76;
pub(crate) const ACTIVE: u32 = 0x24_24_24;
pub(crate) const DARK: u32 = 0x12_12_12;
pub(crate) const CARD: u32 = 0x1a_1a_1a;
pub(crate) const MARK: u32 = 0x3a_3a_3a;
pub(crate) fn ink(value: u32) -> Color {
    crate::ui::theme::color(value)
}
pub(crate) fn label(value: impl Into<String>, size: f32, color: u32) -> El {
    text(value.into())
        .font(TextStyle::new(size, 400.).lh(20.))
        .color(ink(color))
        .offset(0., super::text_scale::label_offset(size))
}
pub(crate) fn mono(value: impl Into<String>, size: f32, color: u32) -> El {
    text(value.into())
        .font(TextStyle::new(size, 400.).mono().lh(20.))
        .color(ink(color))
        .offset(0., super::text_scale::code_offset(size))
}
fn plain_keys(value: &str) -> Vec<Range<usize>> {
    let mut plain: Vec<Range<usize>> = Vec::new();
    for (at, key) in value.char_indices().filter(|(_, key)| key.is_ascii()) {
        let end = at + key.len_utf8();
        match plain.last_mut() {
            Some(last) if last.end == at => last.end = end,
            _ => plain.push(at..end),
        }
    }
    plain
}
pub(crate) fn keys(value: &str, size: f32, color: u32) -> El {
    let spans: Vec<Span> = plain_keys(value)
        .into_iter()
        .map(|run| Span::new(run.start, run.end).mono().size(size))
        .collect();
    label(value, size, color).spans(spans)
}
pub(crate) fn icon(path: &str, size: f32, color: u32) -> El {
    canvas(
        Shape::new()
            .view_box(size, size)
            .stroke_svg(path, 1.2, LineCap::Round, ink(color)),
    )
    .size(size, size)
}
pub(crate) fn close_icon(size: f32, color: u32) -> El {
    canvas(Shape::new().view_box(16., 16.).stroke_svg(
        "M4 4l8 8M12 4l-8 8",
        1.2,
        LineCap::Butt,
        ink(color),
    ))
    .size(size, size)
}
pub(crate) fn button(name: &'static str) -> El {
    row()
        .key(name)
        .label(name)
        .role("button")
        .focusable(true)
        .hover_fill(crate::ui::theme::wash().alpha(0.06))
        .center()
        .h(32.)
        .radius(6.)
}
pub(crate) const HOME: &str = "M3.5 2.5H6a1 1 0 0 1 1 1V6a1 1 0 0 1-1 1H3.5a1 1 0 0 1-1-1V3.5a1 1 0 0 1 1-1ZM10 2.5h2.5a1 1 0 0 1 1 1V6a1 1 0 0 1-1 1H10a1 1 0 0 1-1-1V3.5a1 1 0 0 1 1-1ZM3.5 9H6a1 1 0 0 1 1 1v2.5a1 1 0 0 1-1 1H3.5a1 1 0 0 1-1-1V10a1 1 0 0 1 1-1Z";
pub(crate) const NEW_SESSION: &str = "M9.5 3H3.5v9.5H13V6.5M8 8l5-5";
pub(crate) const SEARCH: &str = "M11.5 7a4.5 4.5 0 1 1-9 0a4.5 4.5 0 1 1 9 0M10.5 10.5 14 14";

#[cfg(test)]
mod tests {
    use super::plain_keys;

    #[test]
    fn a_shortcut_keeps_its_symbols_off_the_code_font_that_lacks_them() {
        let mono = |value: &'static str| -> Vec<&'static str> {
            plain_keys(value)
                .into_iter()
                .map(|run| &value[run])
                .collect()
        };
        assert_eq!(mono("⇧⌘A"), ["A"]);
        assert_eq!(mono("⌃⇧"), [""; 0]);
        assert_eq!(mono("Ctrl+Shift+E"), ["Ctrl+Shift+E"]);
    }
}
