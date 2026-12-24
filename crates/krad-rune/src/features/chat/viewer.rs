use crate::{ui::thumbnail::Gallery, State};
use lens::{Area, Lens};
use rune::{Cursor, Drag, El, Image, Key, KeyEvent, Phase, Provided, Tx, WheelEvent};
use std::{path::PathBuf, rc::Rc, sync::Arc};
pub(crate) use view::view;

mod lens;
#[cfg(test)]
mod tests;
mod view;

const STAGE: &str = "image-viewer-stage";
const LOADING: &str = "Loading image…";
const UNAVAILABLE: &str = "Image unavailable. The file may have been moved or deleted.";
const COPIED: &str = "Copied";
const NOT_COPIED: &str = "Could not copy the image";
const CLICK_SLOP: f32 = 4.;
const KEY_ZOOM: f32 = 1.5;
const KEY_PAN: f32 = 40.;
const NOTCH_ZOOM: f32 = 1.2;
const SCROLL_ZOOM: f32 = 0.01;

#[derive(Clone)]
pub(crate) enum Source {
    File(PathBuf),
    Bytes(Arc<[u8]>),
}

#[derive(Clone)]
pub(crate) struct Photo {
    pub(crate) name: String,
    pub(crate) source: Source,
}

#[derive(Clone, Copy)]
struct Grip {
    offset: [f32; 2],
    moved: bool,
}

#[derive(Clone, Copy)]
enum Step {
    Previous,
    Next,
}

pub(crate) struct Viewer {
    photos: Rc<[Photo]>,
    at: usize,
    opener: Option<String>,
    gallery: Provided<Gallery>,
    image: Image,
    lens: Lens,
    grip: Option<Grip>,
    stage: [f32; 2],
    notice: Option<&'static str>,
}

fn load(gallery: &Gallery, photo: &Photo) -> Image {
    match &photo.source {
        Source::File(path) => gallery.whole_file(path),
        Source::Bytes(bytes) => gallery.whole_bytes(bytes),
    }
}

impl Viewer {
    pub(crate) fn new(
        gallery: Provided<Gallery>,
        photos: Rc<[Photo]>,
        at: usize,
        opener: Option<String>,
    ) -> Option<Self> {
        let image = load(&gallery, photos.get(at)?);
        Some(Self {
            gallery,
            photos,
            at,
            opener,
            image,
            lens: Lens::default(),
            grip: None,
            stage: [0.; 2],
            notice: None,
        })
    }

    fn photo(&self) -> &Photo {
        &self.photos[self.at]
    }

    fn message(&self) -> Option<&'static str> {
        if self.image.error().is_some() {
            Some(UNAVAILABLE)
        } else {
            (!self.image.is_ready()).then_some(LOADING)
        }
    }

    fn area(&self, stage: [f32; 2]) -> Option<Area> {
        Area::new(stage, self.image.intrinsic_size()?)
    }

    fn adjust(&mut self, change: impl FnOnce(Lens, Area) -> Lens) {
        if let Some(area) = self.area(self.stage) {
            self.lens = change(self.lens, area);
        }
    }

    fn staged(&mut self, stage: [f32; 2]) {
        self.stage = stage;
        self.adjust(|lens, area| lens.placed(area, lens.offset()));
    }

    fn step(&mut self, step: Step) {
        let count = self.photos.len();
        if count < 2 {
            return;
        }
        self.at = match step {
            Step::Previous => (self.at + count - 1) % count,
            Step::Next => (self.at + 1) % count,
        };
        self.image = load(&self.gallery, &self.photos[self.at]);
        self.lens = Lens::default();
        self.grip = None;
        self.notice = None;
    }

    fn arrow(&mut self, by: [f32; 2]) {
        let overflows = self
            .area(self.stage)
            .is_some_and(|area| self.lens.can_pan(area));
        if overflows {
            self.adjust(|lens, area| lens.panned(area, by));
        } else if by[0] > 0. {
            self.step(Step::Previous);
        } else if by[0] < 0. {
            self.step(Step::Next);
        }
    }

    fn dragged(&mut self, drag: &Drag) -> bool {
        match drag.phase {
            Phase::Down => {
                self.grip = Some(Grip {
                    offset: self.lens.offset(),
                    moved: false,
                });
            }
            Phase::Move => {
                let by = [drag.x - drag.start_x, drag.y - drag.start_y];
                if let Some(mut grip) = self.grip {
                    grip.moved |= by[0].hypot(by[1]) > CLICK_SLOP;
                    self.grip = Some(grip);
                    if grip.moved {
                        let offset = [grip.offset[0] + by[0], grip.offset[1] + by[1]];
                        self.adjust(|lens, area| lens.placed(area, offset));
                    }
                }
            }
            Phase::Up => {
                let clicked = self.grip.take().is_some_and(|grip| !grip.moved);
                if !clicked || drag.cancelled() {
                    return false;
                }
                let at = [drag.x, drag.y];
                match self.area(self.stage) {
                    Some(area) if self.lens.covers(area, at) => {
                        self.lens = self.lens.toggled(area, Some(at));
                    }
                    _ => return self.message() != Some(LOADING),
                }
            }
        }
        false
    }

    fn wheeled(&mut self, event: WheelEvent) {
        if !event.mods.cmd {
            self.adjust(|lens, area| lens.panned(area, [event.dx, event.dy]));
        } else if !event.momentum {
            let factor = event.ticks.map_or_else(
                || (event.dy * SCROLL_ZOOM).exp(),
                |ticks| NOTCH_ZOOM.powf(ticks),
            );
            self.adjust(|lens, area| lens.scaled(area, factor, Some([event.x, event.y])));
        }
    }
}

pub(crate) fn openable(
    tile: El,
    key: String,
    photos: impl Fn(&State) -> (Rc<[Photo]>, usize) + 'static,
) -> El {
    tile.role("button")
        .focusable(true)
        .cursor(Cursor::ZoomIn)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            let (photos, at) = photos(s);
            open(s, photos, at, Some(key.clone()), tx);
        })
}

pub(super) fn open(
    s: &mut State,
    photos: Rc<[Photo]>,
    at: usize,
    opener: Option<String>,
    tx: &mut Tx,
) {
    let Some(gallery) = s.gallery.clone() else {
        return;
    };
    s.home.viewer = Viewer::new(gallery, photos, at, opener).map(Box::new);
    if s.home.viewer.is_some() {
        tx.focus(STAGE, false);
    }
}

fn close(s: &mut State, tx: &mut Tx) {
    if let Some(opener) = s.home.viewer.take().and_then(|viewer| viewer.opener) {
        tx.focus(opener, false);
    }
}

fn with(s: &mut State, change: impl FnOnce(&mut Viewer)) {
    if let Some(viewer) = s.home.viewer.as_deref_mut() {
        change(viewer);
    }
}

fn copy(s: &mut State, tx: &mut Tx) {
    let Some(viewer) = &s.home.viewer else {
        return;
    };
    if viewer.message().is_some() {
        return;
    }
    let copied = viewer.image.clone();
    tx.copy_image_then(&viewer.image, move |s: &mut State, result, _| {
        with(s, |viewer| {
            if viewer.image.id() == copied.id() {
                viewer.notice = Some(if result.is_ok() { COPIED } else { NOT_COPIED });
            }
        });
    });
}

fn zoom(s: &mut State, factor: f32) {
    with(s, |viewer| {
        viewer.adjust(|lens, area| lens.scaled(area, factor, None));
    });
}

pub(crate) fn key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> Option<bool> {
    let viewer = s.home.viewer.as_deref_mut()?;
    match &event.key {
        Key::Escape => close(s, tx),
        Key::Left => viewer.arrow([KEY_PAN, 0.]),
        Key::Right => viewer.arrow([-KEY_PAN, 0.]),
        Key::Up => viewer.arrow([0., KEY_PAN]),
        Key::Down => viewer.arrow([0., -KEY_PAN]),
        Key::Enter if tx.focused() == Some(STAGE) => {
            viewer.adjust(|lens, area| lens.toggled(area, None));
        }
        Key::Text(text) if text == " " && tx.focused() == Some(STAGE) => {
            viewer.adjust(|lens, area| lens.toggled(area, None));
        }
        Key::Text(text) => return Some(typed(s, text.chars().next())),
        Key::Command(typed_key) => return Some(typed_command(s, *typed_key, tx)),
        _ => return Some(false),
    }
    Some(true)
}

fn typed(s: &mut State, typed: Option<char>) -> bool {
    match typed {
        Some('+' | '=') => zoom(s, KEY_ZOOM),
        Some('-') => zoom(s, KEY_ZOOM.recip()),
        Some('0') => with(s, |viewer| viewer.lens = Lens::default()),
        _ => return false,
    }
    true
}

fn typed_command(s: &mut State, pressed: char, tx: &mut Tx) -> bool {
    if pressed == 'c' {
        copy(s, tx);
        return true;
    }
    typed(s, Some(pressed))
}
