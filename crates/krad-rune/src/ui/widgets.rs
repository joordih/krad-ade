pub(crate) use super::tokens::{
    ACTIVE, BODY, CARD, DARK, FAINT, FG, GOLD, GREEN, MARK, MUTED, RED, SUB, WHITE,
};
use rune::Spring;
use rune::{col, el, row, text, Color, El, Family, TextStyle};
pub(crate) fn c(rgb: u32) -> Color {
    crate::ui::theme::color(rgb)
}
pub(crate) fn hair() -> Color {
    crate::ui::theme::overlay(0xff_ff_ff_14)
}
pub(crate) fn strip(gap: f32) -> El {
    row().center_y().gap(gap)
}
pub(crate) fn clipped_panel() -> El {
    col()
        .fill(c(crate::ui::SURFACE))
        .radius(10.)
        .clip_rounded(10.)
}
pub(crate) fn dot(rgb: u32) -> El {
    el().size(6., 6.).radius(3.).fill(c(rgb))
}
pub(crate) fn space() -> El {
    el().grow(1.)
}
pub(crate) fn font(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight).lh(20.).family(Family::Sans)
}
pub(crate) fn label(t: &str, size: f32, ink: u32) -> El {
    super::tokens::label(t, size, ink)
}
pub(crate) fn compact_body(t: &str, ink: u32) -> El {
    text(t).font(font(13., 400.).lh(19.)).color(c(ink))
}
pub(crate) fn heading(t: &str, size: f32) -> El {
    label(t, size, WHITE).font(font(size, 500.))
}
pub(crate) fn mono(t: &str, size: f32, ink: u32) -> El {
    super::tokens::mono(t, size, ink)
}
pub(crate) fn tab_extension(ext: &str, tone: u32, preview: bool) -> El {
    let badge = mono(ext, 11., tone);
    if preview {
        badge.font(font(11., 400.).mono().italic())
    } else {
        badge
    }
}

pub(crate) fn pixel_art(columns: u8, size: f32, pixel: impl Fn(u8, u8) -> Option<u32>) -> El {
    let pitch = size / f32::from(columns);
    let mut shape = rune::Shape::new();
    for y in 0..columns {
        let mut x = 0;
        while x < columns {
            let start = x;
            let color = pixel(x, y);
            x += 1;
            while x < columns && pixel(x, y) == color {
                x += 1;
            }
            if let Some(rgb) = color {
                shape = shape.rect(
                    [
                        f32::from(start) * pitch,
                        f32::from(y) * pitch,
                        f32::from(x - start) * pitch,
                        pitch,
                    ],
                    c(rgb),
                );
            }
        }
    }
    rune::canvas(shape).size(size, size)
}

pub(crate) fn sized_button(t: &str, h: f32, p: f32, primary: bool) -> El {
    let b = row().center().radius(6.).h(h).px(p).label(t).role("button");
    if primary {
        b.fill(c(0xed_e8_e4))
            .child(label(t, 13., DARK).font(font(13., 500.)))
    } else {
        b.px(p + 1.)
            .border(1., crate::ui::theme::overlay(0xff_ff_ff_1a))
            .hover(hair())
            .child(label(t, 13., BODY))
    }
}

pub(crate) fn selection(
    key: &str,
    index: usize,
    origin: [f32; 2],
    step: [f32; 2],
    size: [f32; 2],
) -> El {
    let offset = f32::from(u16::try_from(index).unwrap_or_default());
    el().key(key)
        .absolute(origin[0] + step[0] * offset, origin[1] + step[1] * offset)
        .size(size[0], size[1])
        .radius(6.)
        .fill(c(ACTIVE))
        .frame_motion(crate::ui::motion::SNAP)
}
pub(crate) const SELECTED: u32 = 0x24_24_24;
pub(crate) const INSET: u32 = 0x12_12_12;
pub(crate) const PRIMARY: u32 = 0xed_e8_e4;
pub(crate) const GOOD: u32 = 0x6b_d5_86;
pub(crate) const BAD: u32 = 0xf1_74_71;
pub(crate) const WARNING: u32 = 0xf2_cf_76;
pub(crate) const SNAP: Spring = Spring::new(0.25, 0.);
pub(crate) const SETTLE: Spring = Spring::new(0.30, 0.);

pub(crate) fn medium(t: &'static str) -> El {
    label(t, 14., FG).font(font(14., 500.))
}

pub(crate) fn small(t: &'static str) -> El {
    label(t, 13., MUTED)
}
pub(crate) fn panel() -> El {
    col().fill(c(0x0016_1616)).radius(10.).h_full()
}
pub(crate) fn line() -> El {
    el().h(1.).fill(crate::ui::theme::wash().alpha(0.08))
}

pub(crate) fn box_el(w: f32, r: f32, ink: u32) -> El {
    el().size(w, w).radius(r).fill(c(ink))
}

pub(crate) fn button(t: &'static str, primary: bool) -> El {
    let base = row().h(32.).px(12.).center().radius(6.);
    if primary {
        base.fill(c(PRIMARY))
            .child(label(t, 13., INSET).font(font(13., 500.)))
    } else {
        base.px(13.)
            .border(1., crate::ui::theme::wash().alpha(0.1))
            .hover_fill(crate::ui::theme::overlay(0xffff_ff0f))
            .child(label(t, 13., FG))
    }
}
pub(crate) fn switch(on: bool, compact: bool) -> El {
    let (w, h) = if compact { (30., 18.) } else { (36., 20.) };
    el().size(w, h)
        .radius(h / 2.)
        .fill(c(if on { PRIMARY } else { 0x3a_3a_3a }))
        .motion(SNAP)
        .child(
            box_el(h - 4., h / 2., if on { INSET } else { MUTED })
                .key("knob")
                .absolute(if on { w - h + 2. } else { 2. }, 2.),
        )
}
pub(crate) fn index(i: usize) -> u16 {
    u16::try_from(i).unwrap_or_default()
}
