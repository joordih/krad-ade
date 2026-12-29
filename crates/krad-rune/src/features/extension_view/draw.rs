use super::style::{fixed, flex, sized, space, styled, tone, words};
use super::text::{details, markdown};
use super::{icons, key_of, style, OpenId, View, ViewInput};
use crate::ui::theme;
use crate::ui::thumbnail;
use crate::ui::tokens::{BODY, DARK, FAINT, MUTED, RED, WHITE};
use crate::ui::widgets::{c, font, label, PRIMARY};
use crate::State;
use krad_extensions::api::view::{
    Align, ButtonVariant, ColorToken, Direction, Element, Enabled, ImageSource, Justify, Node,
    Size, Space, Tone, ViewEvent, Wrap, MAX_GRID_COLUMNS,
};
use krad_extensions::api::{ActionId, Icon, NodeKey};
use krad_palette::tokens::{
    BUTTON_H, CHIP_H, ICON, RADIUS_XS, SPACE_1_5, SPACE_3, TEXT_2XS, TEXT_SM,
};
use rune::{el, icon, row, Beat, Easing, El, GridTrack, ScrollSpec, Sequence, SurfaceFit, Tx};
use std::f32::consts::TAU;
use std::path::{Component, Path, PathBuf};

const NOT_AVAILABLE: &str = "This version of Krad cannot show this part yet.";
const IMAGE_PLACEHOLDER: f32 = 48.;
const LARGEST_IMAGE: f32 = 320.;
const PRESSED_WASH: u32 = 0xffff_ff0f;
const BUTTON_LINE: u32 = 0xffff_ff1a;
const PLACEHOLDER_WASH: f32 = 0.06;
const SPIN: &[Beat] = &[
    Beat::new(0.).rotate(0.),
    Beat::new(0.8).rotate(TAU).easing(Easing::LINEAR),
];

pub(crate) fn view(view: &View) -> El {
    view.element(&view.root)
}

pub(crate) fn message(shown: &str) -> El {
    row()
        .padding(SPACE_3)
        .center()
        .child(label(shown, TEXT_SM, MUTED).wrap())
}

fn is_inside(relative: &Path) -> bool {
    relative
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
}

pub(super) fn bundled(folder: &Path, relative: &Path) -> Option<PathBuf> {
    is_inside(relative).then(|| folder.join(relative))
}

impl View {
    fn elements(&self, base: El, children: &[Node]) -> El {
        base.children(children.iter().map(|child| self.element(child)))
    }

    pub(super) fn element(&self, node: &Node) -> El {
        match &node.element {
            Element::Slider(_) => self
                .sliders
                .get(&node.key)
                .map_or_else(el, |slider| slider.view(self.id, &node.key)),
            _ => self.part(node).key(key_of(self.id, &node.key)),
        }
    }

    fn part(&self, node: &Node) -> El {
        match &node.element {
            Element::Flex {
                direction,
                align,
                justify,
                wrap,
                style,
                children,
            } => {
                let base = styled(flex(*direction, *align, *justify, *wrap), style).min_w(0.);
                base.children(children.iter().map(|child| {
                    let shown = self.element(child);
                    if *direction == Direction::Row && gives_way(child) {
                        shown.shrink()
                    } else {
                        shown
                    }
                }))
            }
            Element::Stack { style, children } => {
                styled(el(), style).children(children.iter().map(|child| {
                    el().key(format!("{}-layer", key_of(self.id, &child.key)))
                        .absolute(0., 0.)
                        .w_full()
                        .h_full()
                        .child(self.element(child))
                }))
            }
            Element::Grid {
                columns,
                style,
                children,
            } => {
                let count = usize::from((*columns).clamp(1, MAX_GRID_COLUMNS));
                let tracks = vec![GridTrack::fr(1.); count];
                self.elements(styled(el(), style).grid_columns(&tracks), children)
            }
            Element::Scroll {
                direction,
                style,
                children,
            } => {
                let base = flex(*direction, Align::Start, Justify::Start, Wrap::NoWrap);
                let base = styled(base, style).min_h(0.);
                let base = match direction {
                    Direction::Row => base.scroll_x(),
                    Direction::Column => base.items_stretch().scroll(ScrollSpec::default()),
                };
                self.elements(base, children)
            }
            Element::Image {
                source,
                width,
                height,
            } => self.image(&node.key, source, *width, *height),
            Element::Button { .. } => button(self.id, node),
            Element::Input { .. } | Element::Toggle { .. } | Element::Select { .. } => {
                self.control(node)
            }
            Element::Form {
                fields,
                submit_label,
                ..
            } => self.form(node, fields, submit_label.as_deref()),
            Element::Tree { .. } => self.tree(node),
            Element::List { count, .. } => self.list(node, *count),
            Element::Table {
                columns,
                count,
                sort,
            } => self.table(node, columns, *count, sort.as_ref()),
            Element::Details { entries } => details(entries),
            Element::Markdown { text } => markdown(key_of(self.id, &node.key), text),
            Element::Stream { lines, .. } => self.stream(node, lines),
            _ => plain(node),
        }
    }

    fn image(&self, key: &NodeKey, source: &ImageSource, width: Size, height: Size) -> El {
        let room = [
            fixed(width).unwrap_or(LARGEST_IMAGE),
            fixed(height).unwrap_or(LARGEST_IMAGE),
        ];
        let image = match source {
            ImageSource::Bundled(relative) => {
                bundled(&self.folder, relative).and_then(|path| thumbnail::fitted(&path, room))
            }
            ImageSource::Png(_) => self
                .pictures
                .get(key)
                .and_then(|bytes| thumbnail::fitted_bytes(bytes, room)),
        };
        let Some(image) = image.filter(rune::Image::is_ready) else {
            return empty_image(width, height);
        };
        let shown = el().pixels_fit(image.pixels(), SurfaceFit::Fit);
        let Some([across, down]) = image.size().map(|size| size.map(points)) else {
            return sized(shown, width, height);
        };
        let shown = shown.aspect_ratio(across / down.max(1.));
        if (width, height) == (Size::Auto, Size::Auto) {
            return shown.w(across.min(LARGEST_IMAGE));
        }
        sized(shown, width, height)
    }
}

fn points(pixels: u32) -> f32 {
    f32::from(u16::try_from(pixels).unwrap_or(u16::MAX))
}

fn gives_way(node: &Node) -> bool {
    match &node.element {
        Element::Text { .. }
        | Element::Slider(_)
        | Element::Input { .. }
        | Element::Form { .. }
        | Element::Tree { .. }
        | Element::List { .. }
        | Element::Table { .. }
        | Element::Details { .. }
        | Element::Markdown { .. }
        | Element::Stream { .. } => true,
        Element::Flex { style, .. }
        | Element::Stack { style, .. }
        | Element::Grid { style, .. }
        | Element::Scroll { style, .. } => fixed(style.width).is_none(),
        _ => false,
    }
}

fn empty_image(width: Size, height: Size) -> El {
    let side = |size| fixed(size).unwrap_or(IMAGE_PLACEHOLDER);
    el().size(side(width), side(height))
        .radius(RADIUS_XS)
        .fill(theme::wash().alpha(PLACEHOLDER_WASH))
}

fn plain(node: &Node) -> El {
    match &node.element {
        Element::Text { text, style } => words(text, *style),
        Element::Icon { icon: named, color } => {
            glyph(*named).color(style::color(color.unwrap_or(ColorToken::TextDefault)))
        }
        Element::Badge { text, tone } => badge(text, *tone),
        Element::Divider => el().h(1.).w_full().fill(style::color(ColorToken::Divider)),
        Element::Spinner => el()
            .size(ICON, ICON)
            .child(glyph(Icon::Loading).color(c(MUTED)))
            .sequence(Sequence::new(SPIN).repeating()),
        _ => label(NOT_AVAILABLE, TEXT_SM, MUTED)
            .wrap()
            .padding(space(Space::Xs)),
    }
}

pub(crate) fn glyph(named: Icon) -> El {
    icon(icons::shape(named), ICON)
}

pub(super) fn badge(shown: &str, meaning: Tone) -> El {
    row()
        .h(CHIP_H)
        .px(SPACE_1_5)
        .center()
        .radius(CHIP_H / 2.)
        .fill(style::color(ColorToken::Chip))
        .child(label(shown, TEXT_2XS, BODY).color(tone(meaning)).nowrap())
}

struct Look {
    ink: u32,
    is_filled: bool,
    is_outlined: bool,
}

const fn look(variant: ButtonVariant, enabled: Enabled) -> Look {
    let (ink, is_filled, is_outlined) = match (enabled, variant) {
        (Enabled::No, _) => (FAINT, false, false),
        (Enabled::Yes, ButtonVariant::Primary) => (DARK, true, false),
        (Enabled::Yes, ButtonVariant::Secondary) => (WHITE, false, true),
        (Enabled::Yes, ButtonVariant::Ghost) => (BODY, false, false),
        (Enabled::Yes, ButtonVariant::Danger) => (RED, false, true),
    };
    Look {
        ink,
        is_filled,
        is_outlined,
    }
}

fn button(view: OpenId, node: &Node) -> El {
    let Element::Button {
        action,
        label: title,
        icon: named,
        variant,
        enabled,
        tooltip,
    } = &node.element
    else {
        return el();
    };
    let look = look(*variant, *enabled);
    let spoken = title.as_deref().or(tooltip.as_deref());
    let mut shown = row()
        .role("button")
        .label(spoken.unwrap_or_else(|| action.as_ref()))
        .center()
        .gap(SPACE_1_5)
        .h(BUTTON_H)
        .radius(RADIUS_XS);
    shown = if title.is_some() {
        shown.px(SPACE_3)
    } else {
        shown.w(BUTTON_H)
    };
    if look.is_filled {
        shown = shown.fill(c(PRIMARY));
    }
    if look.is_outlined {
        shown = shown.border(1., theme::overlay(BUTTON_LINE));
    }
    if let Some(tooltip) = tooltip {
        shown = shown.help(tooltip.clone());
    }
    let shown = shown
        .children(named.map(|named| glyph(named).color(c(look.ink))))
        .children(title.as_ref().map(|title| {
            label(title, TEXT_SM, look.ink)
                .font(font(TEXT_SM, 500.))
                .nowrap()
        }));
    match enabled {
        Enabled::Yes => pressed(view, shown, action, look.is_filled),
        Enabled::No => shown.disabled(true),
    }
}

fn pressed(view: OpenId, shown: El, action: &ActionId, is_filled: bool) -> El {
    let action = action.clone();
    let shown = if is_filled {
        shown
    } else {
        shown.hover_fill(theme::overlay(PRESSED_WASH))
    };
    shown
        .focusable(true)
        .press_on_return()
        .on_press(move |s: &mut State, tx: &mut Tx| {
            let action = action.clone();
            let input = ViewInput::Send(ViewEvent::Click { action });
            s.home.extension_input(view, input, tx);
        })
}
