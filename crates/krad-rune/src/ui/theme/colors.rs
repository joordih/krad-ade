use krad_domain::{IconSet, ThemeColor, WindowMaterial};
use krad_palette::Palette;
use rune::{provided, Color};

use crate::ui::tokens::{BG, DIM, FG, PANEL, RAISED, SOFT};

const HOVER_WEIGHT: f32 = 0.06;
const RAISED_WEIGHT: f32 = 0.062;
const BUBBLE_WEIGHT: f32 = 0.105;
const SELECTION_WEIGHT: f32 = 0.12;
const MARK_WEIGHT: f32 = 0.23;
const WHITE: u32 = 0xff_ffff;
const ALPHA_BITS: u32 = 8;

pub(super) struct Paint {
    pub(super) material: WindowMaterial,
    icons: IconSet,
    light: bool,
    palette: Palette,
    hover: u32,
    raised: u32,
    bubble: u32,
    mark: u32,
    added: u32,
    removed: u32,
    added_mark: u32,
    removed_mark: u32,
}

impl Paint {
    pub(super) fn new(p: Palette, material: WindowMaterial, icons: IconSet, light: bool) -> Self {
        let mix = |color, amount| ThemeColor(p.bg_surface).mix(ThemeColor(color), amount).0;
        Self {
            material,
            icons,
            light,
            hover: mix(p.text_strong, HOVER_WEIGHT),
            raised: mix(p.text_strong, RAISED_WEIGHT),
            bubble: mix(p.text_strong, BUBBLE_WEIGHT),
            mark: mix(p.text_strong, MARK_WEIGHT),
            added: mix(p.diff_added, SELECTION_WEIGHT),
            removed: mix(p.diff_removed, SELECTION_WEIGHT),
            added_mark: mix(p.diff_added, MARK_WEIGHT),
            removed_mark: mix(p.diff_removed, MARK_WEIGHT),
            palette: p,
        }
    }

    fn resolve(&self, rgb: u32) -> u32 {
        let p = &self.palette;
        match rgb {
            BG => p.backdrop_from,
            PANEL => p.bg_surface,
            0x12_1212 | 0x14_1414 | 0x1a_1a1a | 0x1c_1c1c => p.bg_panel,
            0x1f_1f1f | 0x23_2323 => self.hover,
            RAISED => self.raised,
            0x2e_2e2e => self.bubble,
            0x3a_3a3a => self.mark,
            FG | WHITE | 0xed_e8e4 => p.text_strong,
            0xdb_dbdb => p.text_default,
            SOFT => p.text_subtle,
            DIM | 0x75_7575 => p.text_muted,
            0x5c_5c5c => p.text_disabled,
            0x3b_5cf6 | 0xa2_bcff => p.accent,
            0x6b_d586 | 0x96_e3a6 => p.success_fg,
            0x49_c970 => p.diff_added,
            0xf1_7471 => p.error_fg,
            0xfd_e280 | 0xf2_cf76 => p.warning_fg,
            0x00_1401 | 0x14_361d | 0x22_392a | 0x2b_3a33 => self.added,
            0x24_0200 | 0x2a_1818 | 0x3a_2d2d => self.removed,
            0x01_2902 | 0x2c_6b3f => self.added_mark,
            0x43_0501 | 0x7a_1f23 => self.removed_mark,
            0xc3_d4fd | 0x65_d9eb => p.info_fg,
            0xf7_99c6 => p.syntax.keyword,
            0x9e_99f7 => p.syntax.type_name,
            0xff_c1a4 => p.syntax.number,
            _ => rgb,
        }
    }
}

pub(crate) fn color(rgb: u32) -> Color {
    Color::srgb(provided::<Paint>().map_or(rgb, |paint| paint.resolve(rgb)))
}

pub(crate) fn wash() -> Color {
    color(WHITE)
}

pub(crate) fn on_accent() -> Color {
    provided::<Paint>().map_or(Color::WHITE, |paint| Color::srgb(paint.palette.on_accent))
}

pub(crate) fn overlay(rgba: u32) -> Color {
    let source = Color::srgba(rgba);
    if rgba >> ALPHA_BITS == WHITE {
        wash().alpha(source.a)
    } else {
        source
    }
}

pub(crate) fn icon_set() -> IconSet {
    provided::<Paint>().map_or_else(IconSet::default, |paint| paint.icons)
}

pub(crate) fn is_light() -> bool {
    provided::<Paint>().is_some_and(|paint| paint.light)
}

pub(crate) fn syntax(rgb: u32) -> Color {
    let Some(paint) = provided::<Paint>() else {
        return Color::srgb(rgb);
    };
    let p = &paint.palette;
    Color::srgb(match rgb {
        0x6b_d586 => p.syntax.string,
        DIM => p.syntax.comment,
        0xa2_bcff => p.syntax.number,
        _ => paint.resolve(rgb),
    })
}
