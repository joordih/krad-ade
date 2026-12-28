use crate::ui::theme;
use crate::ui::tokens::{ink, BODY, FAINT, FG, GOLD, GREEN, MUTED, PANEL, RED, SOFT};
use crate::ui::widgets::SELECTED;
use krad_extensions::api::view::{
    Align, ColorToken, Direction, Font, Justify, Radius, Size, Space, Style, TextSize, TextStyle,
    Tone, Weight, Wrap,
};
use krad_palette::tokens::{
    LINE_BASE, LINE_LG, LINE_SM, LINE_XS, RADIUS_LG, RADIUS_MD, RADIUS_SM, SPACE_1, SPACE_2,
    SPACE_3, SPACE_5, SPACE_6, TEXT_BASE, TEXT_LG, TEXT_SM, TEXT_XS,
};
use rune::{col, row, text, Color, El};

const ACCENT: u32 = 0x3b_5cf6;
const INFO: u32 = 0xc3_d4fd;
const RAISED_PANEL: u32 = 0x1a_1a1a;
const CHIP: u32 = 0x2e_2e2e;
const HOVER_WASH: f32 = 0.06;
const BORDER_WASH: f32 = 0.12;
const DIVIDER_WASH: f32 = 0.08;
const ROUND: f32 = 9999.;

pub(super) const fn space(space: Space) -> f32 {
    match space {
        Space::None => 0.,
        Space::Xs => SPACE_1,
        Space::Sm => SPACE_2,
        Space::Md => SPACE_3,
        Space::Lg => SPACE_5,
        Space::Xl => SPACE_6,
    }
}

const fn radius(radius: Radius) -> f32 {
    match radius {
        Radius::None => 0.,
        Radius::Sm => RADIUS_SM,
        Radius::Md => RADIUS_MD,
        Radius::Lg => RADIUS_LG,
        Radius::Full => ROUND,
    }
}

const fn text_size(size: TextSize) -> (f32, f32) {
    match size {
        TextSize::Xs => (TEXT_XS, LINE_XS),
        TextSize::Sm => (TEXT_SM, LINE_SM),
        TextSize::Md => (TEXT_BASE, LINE_BASE),
        TextSize::Lg => (TEXT_LG, LINE_LG),
    }
}

const fn weight(weight: Weight) -> f32 {
    match weight {
        Weight::Regular => 400.,
        Weight::Medium => 500.,
        Weight::Bold => 700.,
    }
}

pub(super) fn color(token: ColorToken) -> Color {
    match token {
        ColorToken::TextStrong => ink(FG),
        ColorToken::TextDefault | ColorToken::ChipText => ink(BODY),
        ColorToken::TextSubtle => ink(SOFT),
        ColorToken::TextMuted => ink(MUTED),
        ColorToken::TextDisabled => ink(FAINT),
        ColorToken::Accent => ink(ACCENT),
        ColorToken::OnAccent => theme::on_accent(),
        ColorToken::Success => ink(GREEN),
        ColorToken::Warning => ink(GOLD),
        ColorToken::Error => ink(RED),
        ColorToken::Info => ink(INFO),
        ColorToken::Surface => ink(PANEL),
        ColorToken::Panel => ink(RAISED_PANEL),
        ColorToken::Hover => theme::wash().alpha(HOVER_WASH),
        ColorToken::Selected => ink(SELECTED),
        ColorToken::Border => theme::wash().alpha(BORDER_WASH),
        ColorToken::Divider => theme::wash().alpha(DIVIDER_WASH),
        ColorToken::Chip => ink(CHIP),
    }
}

pub(super) fn tone(tone: Tone) -> Color {
    color(match tone {
        Tone::Neutral => ColorToken::TextDefault,
        Tone::Info => ColorToken::Info,
        Tone::Success => ColorToken::Success,
        Tone::Warning => ColorToken::Warning,
        Tone::Error => ColorToken::Error,
    })
}

pub(super) fn fixed(size: Size) -> Option<f32> {
    match size.bounded() {
        Size::Fixed(points) => Some(f32::from(points)),
        Size::Auto | Size::Fill => None,
    }
}

pub(super) fn sized(base: El, width: Size, height: Size) -> El {
    let base = match (width, fixed(width)) {
        (_, Some(points)) => base.w(points),
        (Size::Fill, None) => base.w_full(),
        _ => base,
    };
    match (height, fixed(height)) {
        (_, Some(points)) => base.h(points),
        (Size::Fill, None) => base.h_full().grow(1.),
        _ => base,
    }
}

pub(super) fn styled(base: El, style: &Style) -> El {
    let mut base = sized(base, style.width, style.height)
        .padding(space(style.padding))
        .gap(space(style.gap))
        .radius(radius(style.radius));
    if let Some(background) = style.background {
        base = base.fill(color(background));
    }
    if let Some(border) = style.border {
        base = base.border(1., color(border));
    }
    base
}

pub(super) fn flex(direction: Direction, align: Align, justify: Justify, wrap: Wrap) -> El {
    let base = match direction {
        Direction::Row => row(),
        Direction::Column => col(),
    };
    let base = match align {
        Align::Start => base.items_start(),
        Align::Center => base.items_center(),
        Align::End => base.items_end(),
        Align::Stretch => base.items_stretch(),
    };
    let base = match justify {
        Justify::Start => base.justify_start(),
        Justify::Center => base.justify_center(),
        Justify::End => base.justify_end(),
        Justify::Between => base.justify_between(),
    };
    match wrap {
        Wrap::Wrap => base.flex_wrap(),
        Wrap::NoWrap => base,
    }
}

pub(super) fn words(shown: &str, style: TextStyle) -> El {
    let (size, line) = text_size(style.size);
    let font = crate::ui::widgets::font(size, weight(style.weight)).lh(line);
    let (font, offset) = match style.font {
        Font::Interface => (font, crate::ui::text_scale::label_offset(size)),
        Font::Mono => (font.mono(), crate::ui::text_scale::code_offset(size)),
    };
    let words = text(shown.to_owned())
        .font(font)
        .color(color(style.color.unwrap_or(ColorToken::TextDefault)))
        .offset(0., offset)
        .min_w(0.);
    match style.wrap {
        Wrap::Wrap => words.wrap(),
        Wrap::NoWrap => words.nowrap().truncate(),
    }
}
