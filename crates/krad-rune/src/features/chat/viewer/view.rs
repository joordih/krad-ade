use super::{close, copy, with, zoom, Source, Step, Viewer, KEY_ZOOM, STAGE};
use crate::{
    ui::{
        self,
        glyphs::{Glyph, Mark},
        tokens::{self, icon, label, WHITE},
    },
    State,
};
use rune::{
    col, el, row, spacer, Color, Cursor, El, KeyEvent, MagnifyEvent, SurfaceFit, Tx, WheelEvent,
};

const ZOOM_IN: &str = "Zoom in";
const ZOOM_OUT: &str = "Zoom out";
pub(super) const PREVIOUS: &str = "Previous image";
pub(super) const NEXT: &str = "Next image";
pub(super) const OPEN: &str = "Open in default app";
pub(super) const CLOSE: &str = "Close image";
pub(super) const COPY: &str = "Copy image";
const COPY_ICON: Mark = Mark::new(Glyph::Copy, "M7 5.5h5q1.5 0 1.5 1.5v5q0 1.5-1.5 1.5H7q-1.5 0-1.5-1.5V7q0-1.5 1.5-1.5ZM10.5 3.5v-.5a.5.5 0 0 0-.5-.5H3a.5.5 0 0 0-.5.5v7a.5.5 0 0 0 .5.5h.5");
const OPEN_ICON: Mark = Mark::new(
    Glyph::External,
    "M9.5 2.5h4v4M13.5 2.5 7.5 8.5M7 3.5H3.5a1 1 0 0 0-1 1v8a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1V9",
);
const ZOOM_IN_ICON: Mark = Mark::new(Glyph::Add, "M8 3v10M3 8h10");
const ZOOM_OUT_ICON: Mark = Mark::new(Glyph::Remove, "M3 8h10");
const PREVIOUS_ICON: Mark = Mark::new(Glyph::ChevronLeft, "M10 3.5 5.5 8l4.5 4.5");
const NEXT_ICON: Mark = Mark::new(Glyph::ChevronRight, "M6 3.5 10.5 8 6 12.5");
const CLOSE_ICON: Mark = Mark::new(Glyph::Close, "M4 4l8 8M12 4l-8 8");
const ICON_SIZE: f32 = 16.;
const BUTTON: f32 = 32.;
const TEXT_SIZE: f32 = 13.;
pub(super) const BAR: f32 = 48.;
const BAR_INSET: f32 = 16.;
const BACKDROP: f32 = 0.86;
const HOVER: f32 = 0.14;
const VEIL: f32 = 0.6;
const UNDERLAY: f32 = 0.14;
const NOT_OPENED: &str = "Could not open the image";

fn control(name: &'static str, mark: Mark) -> El {
    tokens::button(name)
        .help(name)
        .size(BUTTON, BUTTON)
        .hover_fill(Color::WHITE.alpha(HOVER))
        .child(icon(mark, ICON_SIZE, WHITE).color(Color::WHITE))
}

fn text(value: impl Into<String>) -> El {
    label(value, TEXT_SIZE, WHITE).color(Color::WHITE)
}

pub(super) fn title(viewer: &Viewer) -> String {
    let name = &viewer.photo().name;
    match viewer.photos.len() {
        1 => name.clone(),
        count => format!("{name} ({}/{count})", viewer.at + 1),
    }
}

fn bar(viewer: &Viewer, width: f32) -> El {
    let mut bar = row()
        .absolute(0., ui::BAR_HEIGHT)
        .size(width, BAR)
        .fill(Color::BLACK.alpha(VEIL))
        .px(BAR_INSET)
        .gap(4.)
        .center_y()
        .child(
            text(title(viewer))
                .key("image-viewer-title")
                .truncate()
                .min_w(0.)
                .shrink(),
        )
        .child(spacer());
    if let Some(notice) = viewer.notice {
        bar = bar.child(text(notice).key("image-viewer-notice").role("status"));
    }
    if viewer.message().is_none() {
        bar = bar
            .child(
                control(ZOOM_OUT, ZOOM_OUT_ICON)
                    .on_press(|s: &mut State| zoom(s, KEY_ZOOM.recip())),
            )
            .child(control(ZOOM_IN, ZOOM_IN_ICON).on_press(|s: &mut State| zoom(s, KEY_ZOOM)))
            .child(control(COPY, COPY_ICON).on_press(copy));
    }
    if let Source::File(path) = &viewer.photo().source {
        let path = path.clone();
        bar = bar.child(
            control(OPEN, OPEN_ICON).on_press(move |s: &mut State, tx: &mut Tx| {
                if tx.open_path(&path).is_err() {
                    with(s, |viewer| viewer.notice = Some(NOT_OPENED));
                }
            }),
        );
    }
    bar.child(control(CLOSE, CLOSE_ICON).on_press(close))
}

fn stage(viewer: &Viewer, size: [f32; 2]) -> El {
    let area = viewer.area(size);
    let name = &viewer.photo().name;
    let message = viewer.message();
    let cursor = match area {
        None => Cursor::Default,
        Some(_) if viewer.grip.is_some_and(|grip| grip.moved) => Cursor::Grabbing,
        Some(area) if viewer.lens.can_pan(area) => Cursor::Grab,
        Some(_) if viewer.lens.is_fitted() => Cursor::ZoomIn,
        Some(_) => Cursor::ZoomOut,
    };
    let mut stage = el()
        .key(STAGE)
        .label(message.map_or_else(|| name.clone(), |message| format!("{name}. {message}")))
        .role("img")
        .focusable(true)
        .absolute(0., ui::BAR_HEIGHT + BAR)
        .size(size[0], size[1])
        .clip_x()
        .clip_y()
        .cursor(cursor)
        .on_layout_tx(|s: &mut State, [_, _, w, h], tx| {
            with(s, |viewer| viewer.staged([w, h]));
            tx.live_only();
        })
        .on_drag(|s: &mut State, drag, tx| {
            let leaves = s
                .home
                .viewer
                .as_deref_mut()
                .is_some_and(|viewer| viewer.dragged(drag));
            if leaves {
                close(s, tx);
            }
        })
        .on_wheel(|s: &mut State, event: WheelEvent, _: &mut Tx| {
            with(s, |viewer| viewer.wheeled(event));
            true
        })
        .on_magnify(|s: &mut State, event: MagnifyEvent, _: &mut Tx| {
            with(s, |viewer| {
                viewer.adjust(|lens, area| {
                    lens.scaled(area, 1. + event.delta, Some([event.x, event.y]))
                });
            });
            true
        });
    if let Some(area) = area {
        let [x, y, w, h] = viewer.lens.bounds(area);
        stage = stage.child(
            el().key("image-viewer-picture")
                .absolute(x, y)
                .size(w, h)
                .fill(Color::WHITE.alpha(UNDERLAY))
                .pixels_fit(viewer.image.pixels(), SurfaceFit::Fill),
        );
    } else if let Some(message) = message {
        stage = stage.child(
            col()
                .absolute(0., 0.)
                .size(size[0], size[1])
                .center()
                .items_center()
                .child(text(message).key("image-viewer-message")),
        );
    }
    stage
}

fn turn(name: &'static str, mark: Mark, x: f32, y: f32, step: Step) -> El {
    control(name, mark)
        .absolute(x, y)
        .fill(Color::BLACK.alpha(VEIL))
        .on_press(move |s: &mut State| with(s, |viewer| viewer.step(step)))
}

pub(crate) fn view(viewer: &Viewer, (width, height): (f32, f32)) -> El {
    let top = ui::BAR_HEIGHT + BAR;
    let size = [width, (height - top).max(0.)];
    let mut root = el()
        .key("image-viewer")
        .role("dialog")
        .label(title(viewer))
        .absolute(0., 0.)
        .size(width, height)
        .fill(Color::BLACK.alpha(BACKDROP))
        .modal_tx(false, close)
        .on_key(|s: &mut State, event: &KeyEvent, tx: &mut Tx| {
            super::key(s, event, tx).unwrap_or(false)
        })
        .on_wheel(|_: &mut State, _: WheelEvent, _: &mut Tx| true)
        .on_magnify(|_: &mut State, _: MagnifyEvent, _: &mut Tx| true)
        .child(stage(viewer, size))
        .child(bar(viewer, width));
    if viewer.photos.len() > 1 {
        let middle = top + (size[1] - BUTTON) / 2.;
        let right = width - BUTTON - BAR_INSET;
        root = root
            .child(turn(
                PREVIOUS,
                PREVIOUS_ICON,
                BAR_INSET,
                middle,
                Step::Previous,
            ))
            .child(turn(NEXT, NEXT_ICON, right, middle, Step::Next));
    }
    root
}
