use crate::ui::glyphs::{Glyph, Mark};
use crate::ui::tokens::{icon, label, DIM, FG};
use rune::{el, provided, row, Color, El, Image, ImageCache, SurfaceFit, Waker};
use std::{
    cell::{OnceCell, RefCell},
    collections::HashMap,
    path::{Path, PathBuf},
};

pub(crate) const TILE: f32 = 56.;
pub(crate) const TRAY_HEIGHT: f32 = 68.;
const TILE_RADIUS: f32 = 8.;
const REMOVE_SIZE: f32 = 18.;
const REMOVE_INSET: f32 = 4.;
const REMOVE_VEIL: f32 = 0.65;
const CROSS: Mark = Mark::new(Glyph::Close, "M3 3l4 4M7 3l-4 4");
const PIXELS_PER_POINT: f32 = 2.;
const KEPT_FILES: usize = 64;
const ANTIGRAVITY: &[u8] = include_bytes!("../../../../assets/icons/brand-antigravity-color.svg");

pub(crate) struct Gallery {
    cache: ImageCache,
    files: RefCell<HashMap<PathBuf, Image>>,
    antigravity: OnceCell<Image>,
}

impl Gallery {
    pub(crate) fn new(waker: Waker) -> Self {
        Self {
            cache: ImageCache::new(waker),
            files: RefCell::default(),
            antigravity: OnceCell::new(),
        }
    }

    fn file(&self, path: &Path) -> Image {
        let mut files = self.files.borrow_mut();
        if let Some(image) = files.get(path) {
            return image.clone();
        }
        if files.len() >= KEPT_FILES {
            files.clear();
        }
        let image = self
            .cache
            .file_resized(path, [TILE, TILE], PIXELS_PER_POINT, SurfaceFit::Fill);
        files.insert(path.to_owned(), image.clone());
        image
    }
}

pub(crate) fn of_file(path: &Path) -> Option<Image> {
    provided::<Gallery>().map(|gallery| gallery.file(path))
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
        gallery
            .cache
            .load_resized(bytes, [TILE, TILE], PIXELS_PER_POINT, SurfaceFit::Fill)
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
    let mut tile = row()
        .key(key)
        .label(name)
        .help(name)
        .size(TILE, TILE)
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
                .size(TILE, TILE)
                .radius(TILE_RADIUS)
                .pixels_fit(image.pixels(), SurfaceFit::Fill),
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
        sync::Arc,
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
}
