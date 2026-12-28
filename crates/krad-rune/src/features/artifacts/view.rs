use super::{input, Model, Step};
use crate::{
    ui::{
        glyphs::{Glyph, Mark},
        theme::wash,
        tokens::{button, icon, label, DIM, FG, SOFT},
        Load,
    },
    State,
};
use krad_artifacts::wire::{HostMsg, PageCursor, Point, Press, Viewport};
use krad_domain::{ArtifactInfo, ArtifactVersion};
use rune::{col, el, row, Align, Color, Cursor, Drag, El, KeyEvent, PointerButton, SurfaceFit, Tx};

pub(crate) const PAGE: &str = "artifact-page";
pub(crate) const EARLIER: &str = "Earlier version";
pub(crate) const LATER: &str = "Later version";
pub(crate) const RETRY: &str = "Try again";
const EARLIER_ICON: Mark = Mark::new(Glyph::ChevronLeft, "M10 3 5 8l5 5");
const LATER_ICON: Mark = Mark::new(Glyph::ChevronRight, "M6 3l5 5-5 5");
const EMPTY: &str = "No artifacts yet";
const EMPTY_HINT: &str = "Ask the chat for a page: a dashboard, a diagram or a mockup.";
const LOADING: &str = "Loading artifacts…";
const OPENING: &str = "Opening…";
const HEADER: f32 = 36.;
const CONTROL: f32 = 26.;
const CHIP: f32 = 180.;
const CARET_WIDTH: f32 = 1.;

pub(crate) fn chip_key(info: &ArtifactInfo) -> String {
    format!("artifact-chip-{}", info.id)
}

fn chip(info: &ArtifactInfo, is_shown: bool) -> El {
    let artifact = info.id;
    row()
        .key(chip_key(info))
        .label(info.title.to_string())
        .role("tab")
        .checked(is_shown)
        .focusable(true)
        .press_on_return()
        .h(CONTROL)
        .max_w(CHIP)
        .px(8.)
        .radius(6.)
        .center_y()
        .fill(if is_shown {
            wash().alpha(0.08)
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(wash().alpha(0.06))
        .child(
            label(info.title.as_str(), 13., if is_shown { FG } else { SOFT })
                .min_w(0.)
                .truncate(),
        )
        .on_press(move |s: &mut State| s.home.artifacts.open(artifact))
}

fn stepper(name: &'static str, mark: Mark, step: Step, is_enabled: bool) -> El {
    let control = button(name)
        .help(name)
        .press_on_return()
        .size(CONTROL, CONTROL)
        .child(icon(mark, 14., if is_enabled { SOFT } else { DIM }));
    if is_enabled {
        control.on_press(move |s: &mut State| s.home.artifacts.step(step))
    } else {
        control.disabled(true)
    }
}

fn versions(version: ArtifactVersion, latest: ArtifactVersion) -> El {
    row()
        .key("artifact-versions")
        .gap(2.)
        .center_y()
        .child(stepper(
            EARLIER,
            EARLIER_ICON,
            Step::Earlier,
            version > ArtifactVersion::FIRST,
        ))
        .child(label(format!("Version {version} of {latest}"), 12., DIM))
        .child(stepper(LATER, LATER_ICON, Step::Later, version < latest))
}

fn header(model: &Model) -> El {
    let edition = model.edition();
    let mut strip = row()
        .key("artifact-list")
        .role("tablist")
        .label("Artifacts")
        .focus_group()
        .no_focus_follows()
        .grow(1.)
        .min_w(0.)
        .h(HEADER)
        .gap(4.)
        .center_y()
        .scroll_x();
    for info in &model.known {
        let is_shown = edition.is_some_and(|edition| edition.artifact == info.id);
        strip = strip.child(chip(info, is_shown));
    }
    let versions = edition
        .zip(model.info())
        .filter(|(_, info)| info.latest > ArtifactVersion::FIRST)
        .map(|(edition, info)| versions(edition.version, info.latest));
    row()
        .key("artifact-header")
        .h(HEADER)
        .px(10.)
        .gap(8.)
        .center_y()
        .child(strip)
        .children(versions)
}

fn notice(title: &str, hint: Option<&str>) -> El {
    col()
        .grow(1.)
        .center()
        .gap(4.)
        .px(24.)
        .child(label(title, 14., SOFT).wrap())
        .children(hint.map(|hint| label(hint, 13., DIM).wrap()))
}

const fn pointer(cursor: PageCursor) -> Cursor {
    match cursor {
        PageCursor::Arrow => Cursor::Default,
        PageCursor::Hand => Cursor::Pointer,
        PageCursor::Text => Cursor::Text,
    }
}

fn page(model: &Model) -> El {
    let painter = &model.painter;
    let popup = painter.popup().map(|(area, surface)| {
        el().key("artifact-popup")
            .absolute(area.x, area.y)
            .size(area.width, area.height)
            .native_surface(surface, SurfaceFit::Fill)
            .surface_anchor(Align::Start, Align::Start)
            .surface_unscaled(true)
    });
    let caret = painter.caret().map(|area| {
        el().key("artifact-caret")
            .absolute(area.x, area.y)
            .size(CARET_WIDTH, area.height)
            .ime_cursor()
    });
    let opening = (!painter.is_painted()).then(|| label(OPENING, 13., DIM));
    let title = model.info().map_or("", |info| info.title.as_str());
    el().key(PAGE)
        .label(title)
        .role("document")
        .grow(1.)
        .w_full()
        .min_h(0.)
        .center()
        .focusable(true)
        .cursor(pointer(painter.cursor()))
        .pointer_buttons([PointerButton::Middle, PointerButton::Secondary])
        .native_surface(painter.surface(), SurfaceFit::Fit)
        .surface_anchor(Align::Start, Align::Start)
        .surface_unscaled(true)
        .on_layout_tx(|s: &mut State, [_, _, width, height], tx: &mut Tx| {
            s.home.artifacts.painter.place(Viewport {
                width,
                height,
                scale: tx.scale(),
            });
        })
        .on_pointer_move_local(|s: &mut State, moved, tx: &mut Tx| {
            if !moved.pressing {
                let at = Point {
                    x: moved.x,
                    y: moved.y,
                };
                let modifiers = input::modifiers(tx.mods());
                let painter = &s.home.artifacts.painter;
                painter.tell(|tab| HostMsg::PointerMove { tab, at, modifiers });
            }
            tx.live_only();
        })
        .on_hover_change(|s: &mut State, is_inside, tx: &mut Tx| {
            if !is_inside {
                let painter = &s.home.artifacts.painter;
                painter.tell(|tab| HostMsg::PointerLeave { tab });
            }
            tx.live_only();
        })
        .on_drag(|s: &mut State, drag: &mut Drag, tx: &mut Tx| input::drag(s, drag, tx))
        .on_wheel(|s: &mut State, wheel, tx: &mut Tx| {
            let at = Point {
                x: wheel.x,
                y: wheel.y,
            };
            let by = Point {
                x: wheel.dx,
                y: wheel.dy,
            };
            let modifiers = input::modifiers(wheel.mods);
            s.home.artifacts.painter.tell(|tab| HostMsg::Wheel {
                tab,
                at,
                by,
                modifiers,
            });
            tx.live_only();
            true
        })
        .on_key(|s: &mut State, event: &KeyEvent, _: &mut Tx| input::key(s, event, Press::Down))
        .on_key_up(|s: &mut State, event: &KeyEvent, _: &mut Tx| input::key(s, event, Press::Up))
        .children(opening)
        .children(popup)
        .children(caret)
}

pub(crate) fn view(model: &Model) -> El {
    let shell = col().key("artifacts-content").grow(1.).min_h(0.);
    if let Some(problem) = model.problem() {
        let retry = button(RETRY)
            .press_on_return()
            .h(CONTROL)
            .px(10.)
            .child(label(RETRY, 13., FG))
            .on_press(|s: &mut State| s.home.artifacts.retry());
        return shell.child(header(model)).child(
            col()
                .grow(1.)
                .center()
                .gap(8.)
                .px(24.)
                .child(label(problem, 14., SOFT).wrap())
                .child(retry),
        );
    }
    if model.edition().is_none() {
        let is_loading =
            model.chat.is_some() && matches!(model.listing, Load::Idle | Load::Pending(_));
        return shell.child(if is_loading {
            notice(LOADING, None)
        } else {
            notice(EMPTY, Some(EMPTY_HINT))
        });
    }
    shell.child(header(model)).child(page(model))
}
