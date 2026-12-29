use crate::ui::glyphs::{Glyph, Mark};
use crate::ui::tokens::{icon, label, DIM, FG};
use rune::{el, provided, row, Color, El, Image, ImageCache, SurfaceFit, Waker};
use std::{
    cell::{OnceCell, RefCell},
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(crate) const TILE: f32 = 56.;
pub(crate) const TRAY_HEIGHT: f32 = 68.;
pub(crate) const GRID: f32 = 100.;
pub(crate) const WIDE: [f32; 2] = [200., 125.];
pub(crate) const PREVIEW: [f32; 2] = [432., 192.];
const TILE_RADIUS: f32 = 8.;
const REMOVE_SIZE: f32 = 18.;
const REMOVE_INSET: f32 = 4.;
const REMOVE_VEIL: f32 = 0.65;
const CROSS: Mark = Mark::new(Glyph::Close, "M3 3l4 4M7 3l-4 4");
const PIXELS_PER_POINT: f32 = 2.;
const WHOLE_VECTOR_SIZE: f32 = 1024.;
const KEPT_FILES: usize = 64;
const ANTIGRAVITY: &[u8] = include_bytes!("../../../../assets/icons/brand-antigravity-color.svg");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Crop {
    Tile,
    Grid,
    Wide,
    Alone,
}

impl Crop {
    const fn frame(self) -> ([f32; 2], SurfaceFit) {
        match self {
            Self::Tile => ([TILE, TILE], SurfaceFit::Fill),
            Self::Grid => ([GRID, GRID], SurfaceFit::Fill),
            Self::Wide => (WIDE, SurfaceFit::Fill),
            Self::Alone => (PREVIEW, SurfaceFit::Fit),
        }
    }
}

pub(crate) struct Gallery {
    cache: ImageCache,
    files: RefCell<HashMap<Crop, HashMap<PathBuf, Image>>>,
    fitted: RefCell<HashMap<(PathBuf, [u32; 2]), Image>>,
    awaited: RefCell<Vec<Image>>,
    antigravity: OnceCell<Image>,
}

impl Gallery {
    pub(crate) fn new(waker: Waker) -> Self {
        Self {
            cache: ImageCache::new(waker),
            files: RefCell::default(),
            fitted: RefCell::default(),
            awaited: RefCell::default(),
            antigravity: OnceCell::new(),
        }
    }

    fn awaiting(&self, image: Image) -> Image {
        if !is_settled(&image) {
            self.awaited.borrow_mut().push(image.clone());
        }
        image
    }

    pub(crate) fn poll(&self) -> bool {
        let mut awaited = self.awaited.borrow_mut();
        let before = awaited.len();
        awaited.retain(|image| !is_settled(image));
        awaited.len() < before
    }

    fn file(&self, path: &Path, crop: Crop) -> Image {
        let mut files = self.files.borrow_mut();
        let images = files.entry(crop).or_default();
        if let Some(image) = images.get(path) {
            return image.clone();
        }
        if images.len() >= KEPT_FILES {
            images.clear();
        }
        let (size, fit) = crop.frame();
        let image = self.awaiting(self.cache.file_resized(path, size, PIXELS_PER_POINT, fit));
        images.insert(path.to_owned(), image.clone());
        image
    }

    fn fitted(&self, path: &Path, room: [f32; 2]) -> Image {
        let key = (path.to_owned(), room.map(f32::to_bits));
        let mut images = self.fitted.borrow_mut();
        if let Some(image) = images.get(&key) {
            return image.clone();
        }
        if images.len() >= KEPT_FILES {
            images.clear();
        }
        let image =
            self.awaiting(
                self.cache
                    .file_resized(path, room, PIXELS_PER_POINT, SurfaceFit::Fit),
            );
        images.insert(key, image.clone());
        image
    }

    pub(crate) fn whole_file(&self, path: &Path) -> Image {
        self.awaiting(self.cache.file(path, WHOLE_VECTOR_SIZE, PIXELS_PER_POINT))
    }

    pub(crate) fn whole_bytes(&self, bytes: &Arc<[u8]>) -> Image {
        self.awaiting(self.cache.load(Arc::clone(bytes)))
    }
}

fn is_settled(image: &Image) -> bool {
    image.is_ready() || image.error().is_some()
}

pub(crate) fn of_file(path: &Path, crop: Crop) -> Option<Image> {
    provided::<Gallery>().map(|gallery| gallery.file(path, crop))
}

pub(crate) fn fitted(path: &Path, room: [f32; 2]) -> Option<Image> {
    provided::<Gallery>().map(|gallery| gallery.fitted(path, room))
}

pub(crate) fn fitted_bytes(bytes: &Arc<[u8]>, room: [f32; 2]) -> Option<Image> {
    provided::<Gallery>().map(|gallery| {
        gallery.awaiting(gallery.cache.load_resized(
            Arc::clone(bytes),
            room,
            PIXELS_PER_POINT,
            SurfaceFit::Fit,
        ))
    })
}

pub(crate) fn antigravity(size: f32) -> Option<Image> {
    provided::<Gallery>().map(|gallery| {
        gallery
            .antigravity
            .get_or_init(|| gallery.cache.svg(ANTIGRAVITY, size, PIXELS_PER_POINT))
            .clone()
    })
}

pub(crate) fn of_bytes(bytes: &[u8]) -> Option<Image> {
    provided::<Gallery>().map(|gallery| {
        gallery.awaiting(gallery.cache.load_resized(
            bytes,
            [TILE, TILE],
            PIXELS_PER_POINT,
            SurfaceFit::Fill,
        ))
    })
}

pub(crate) fn tray(key: &'static str) -> El {
    row()
        .key(key)
        .scroll_x()
        .h(TRAY_HEIGHT)
        .px(16.)
        .pt(TRAY_HEIGHT - TILE)
        .gap(8.)
}

pub(crate) fn tile(key: String, name: &str, format: &str, image: Option<&Image>) -> El {
    tile_of([TILE, TILE], Crop::Tile, key, name, format, image)
}

pub(crate) fn tile_of(
    size: [f32; 2],
    crop: Crop,
    key: String,
    name: &str,
    format: &str,
    image: Option<&Image>,
) -> El {
    let mut tile = row()
        .key(key)
        .label(name)
        .help(name)
        .size(size[0], size[1])
        .min_w(TILE)
        .radius(TILE_RADIUS)
        .center()
        .fill(crate::ui::theme::wash().alpha(0.06));
    if !image.is_some_and(Image::is_ready) {
        tile = tile.child(label(format, 11., DIM));
    }
    if let Some(image) = image {
        tile = tile.child(
            el().absolute(0., 0.)
                .w_full()
                .h_full()
                .radius(TILE_RADIUS)
                .pixels_fit(image.pixels(), crop.frame().1),
        );
    }
    tile.border(1., crate::ui::theme::wash().alpha(0.12))
}

pub(crate) fn remove(key: String, name: &str) -> El {
    row()
        .key(key)
        .label(name)
        .role("button")
        .focusable(true)
        .absolute(TILE - REMOVE_SIZE - REMOVE_INSET, REMOVE_INSET)
        .size(REMOVE_SIZE, REMOVE_SIZE)
        .radius(REMOVE_SIZE / 2.)
        .center()
        .fill(Color::BLACK.alpha(REMOVE_VEIL))
        .hover_fill(Color::BLACK)
        .child(icon(CROSS, 10., FG).color(Color::WHITE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        thread,
        time::{Duration, Instant},
    };

    const DEADLINE: Duration = Duration::from_secs(10);
    const POLL: Duration = Duration::from_millis(5);

    #[test]
    fn the_full_colour_antigravity_mark_can_be_drawn() {
        let gallery = Gallery::new(Arc::new(|| {}));
        let image = gallery.cache.svg(ANTIGRAVITY, 16., PIXELS_PER_POINT);
        let started = Instant::now();
        while !image.is_ready() && image.error().is_none() && started.elapsed() < DEADLINE {
            thread::sleep(POLL);
        }
        assert!(image.error().is_none());
        assert!(image.is_ready());
    }

    #[test]
    fn a_decoded_picture_asks_for_one_more_view() {
        let gallery = Gallery::new(Arc::new(|| {}));
        assert!(!gallery.poll());
        gallery.file(Path::new("/missing/krad/shot.png"), Crop::Tile);
        let started = Instant::now();
        while !gallery.poll() {
            assert!(started.elapsed() < DEADLINE);
            thread::sleep(POLL);
        }
        assert!(!gallery.poll());
    }
}
