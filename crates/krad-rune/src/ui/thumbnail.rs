use crate::ui::tokens::{icon, label, DIM, FG};
use rune::{el, provided, row, Color, El, Image, ImageCache, SurfaceFit, Waker};
use std::{
    cell::RefCell,
    collections::HashMap,
    path::{Path, PathBuf},
};

pub(crate) const TILE: f32 = 56.;
pub(crate) const TRAY_HEIGHT: f32 = 68.;
const TILE_RADIUS: f32 = 8.;
const REMOVE_SIZE: f32 = 18.;
const REMOVE_INSET: f32 = 4.;
const REMOVE_VEIL: f32 = 0.65;
const CROSS: &str = "M3 3l4 4M7 3l-4 4";
const PIXELS_PER_POINT: f32 = 2.;
const KEPT_FILES: usize = 64;

pub(crate) struct Gallery {
    cache: ImageCache,
    files: RefCell<HashMap<PathBuf, Image>>,
}

impl Gallery {
    pub(crate) fn new(waker: Waker) -> Self {
        Self {
            cache: ImageCache::new(waker),
            files: RefCell::default(),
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
