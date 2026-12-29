use super::{icon, row, El, Model, State, Tx, COMPOSER_HEIGHT, DIM};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    features::chat::{
        format_label, pasted, pick_images, pictures,
        viewer::{self, Photo, Source},
        Offer, ATTACH_HELP, ATTACH_LABEL, IMAGE_EXTENSIONS,
    },
    runtime::bridge::MAX_IMAGES,
    ui::thumbnail::{self, Crop},
};
use krad_domain::ImageFormat;
use rune::{ClipboardContent, Image};
use std::{cell::OnceCell, path::PathBuf, sync::Arc};

const ADD: Mark = Mark::new(Glyph::Add, "M8 3v10M3 8h10");

struct Held {
    id: String,
    offer: Offer,
    pasted: OnceCell<Option<Image>>,
}

impl Held {
    fn format(&self) -> &'static str {
        match &self.offer {
            Offer::Pasted(image) => format_label(image.format),
            Offer::File(path) => ImageFormat::try_from(path.as_path()).map_or("", format_label),
            Offer::NoClipboardImage => "",
        }
    }

    fn preview(&self) -> Option<Image> {
        match &self.offer {
            Offer::Pasted(image) => self
                .pasted
                .get_or_init(|| thumbnail::of_bytes(&image.bytes))
                .clone(),
            Offer::File(path) => thumbnail::of_file(path, Crop::Tile),
            Offer::NoClipboardImage => None,
        }
    }
}

#[derive(Default)]
pub(super) struct Images {
    held: Vec<Held>,
    added: usize,
    owner: Arc<()>,
    pub(super) hovered: bool,
    pub(super) problem: Option<String>,
}

impl Images {
    fn hold(&mut self, id: String, offer: Offer) {
        self.held.push(Held {
            id,
            offer,
            pasted: OnceCell::new(),
        });
    }
}

impl Model {
    pub(crate) fn dismiss_image_picker(&mut self) {
        self.images.owner = Arc::default();
        self.images.hovered = false;
    }

    pub(crate) fn outgoing_text(&self) -> String {
        pictures::outgoing(&self.draft)
    }

    fn shown_images(&self) -> impl Iterator<Item = &Held> {
        pictures::ids(&self.draft)
            .into_iter()
            .filter_map(|id| self.images.held.iter().find(|held| held.id == id))
    }

    fn photos(&self) -> impl Iterator<Item = Photo> + '_ {
        self.shown_images().map(|held| Photo {
            name: held.offer.name(),
            source: match &held.offer {
                Offer::Pasted(image) => Source::Bytes(image.bytes.as_slice().into()),
                Offer::File(path) => Source::File(path.clone()),
                Offer::NoClipboardImage => Source::Bytes(Arc::default()),
            },
        })
    }

    pub(super) fn has_images(&self) -> bool {
        self.shown_images().next().is_some()
    }

    fn add_image(&mut self, offer: Offer) -> bool {
        if self.shown_images().count() >= MAX_IMAGES {
            self.images.problem = Some(format!("A message can carry up to {MAX_IMAGES} images."));
            return false;
        }
        self.images.problem = None;
        let id = format!("new-image-{}", self.images.added);
        self.images.added += 1;
        pictures::insert(&mut self.draft, &id, &offer.name());
        self.images.hold(id, offer);
        true
    }

    fn add_files(&mut self, files: &[PathBuf]) -> bool {
        let mut handled = false;
        for path in files
            .iter()
            .filter(|path| ImageFormat::try_from(path.as_path()).is_ok())
        {
            handled = true;
            if !self.add_image(Offer::File(path.clone())) {
                break;
            }
        }
        handled
    }

    fn paste_images(&mut self, content: &ClipboardContent, explicit: bool) -> bool {
        if self.add_files(content.files()) {
            return true;
        }
        if !explicit && !content.text().is_empty() {
            return false;
        }
        if let Some(offer) = pasted(content) {
            self.add_image(offer);
            return true;
        }
        if explicit {
            self.images.problem = Some("The clipboard holds no image.".into());
        }
        false
    }

    pub(crate) fn take_images(&mut self) -> Vec<Offer> {
        let mut held = std::mem::take(&mut self.images).held;
        pictures::ids(&self.draft)
            .into_iter()
            .filter_map(|id| {
                let at = held.iter().position(|held| held.id == id)?;
                Some(held.swap_remove(at).offer)
            })
            .collect()
    }

    pub(crate) fn restore_images(&mut self, offers: Vec<Offer>) {
        let mut ids = pictures::ids(&self.draft).into_iter();
        for offer in offers {
            match ids.next() {
                Some(id) => self.images.hold(id, offer),
                None => {
                    self.add_image(offer);
                }
            }
        }
    }

    pub(super) fn composer_height(&self) -> f32 {
        COMPOSER_HEIGHT
            + if self.has_images() {
                thumbnail::TRAY_HEIGHT
            } else {
                0.
            }
    }
}

pub(super) fn button(pending: bool) -> El {
    let button = row()
        .size(32., 32.)
        .center()
        .radius(6.)
        .key("new-chat-attach")
        .label(ATTACH_LABEL)
        .role("button")
        .help(ATTACH_HELP)
        .child(icon(ADD, 16., DIM));
    if pending {
        return button;
    }
    button
        .focusable(true)
        .hover_fill(crate::ui::theme::wash().alpha(0.06))
        .on_press(|s: &mut State, tx: &mut Tx| {
            s.home.start_chat.dismiss_picker();
            let owner = Arc::clone(&s.home.start_chat.images.owner);
            pick_images(tx, move |s, result, tx| {
                let chat = &mut s.home.start_chat;
                if !Arc::ptr_eq(&owner, &chat.images.owner) {
                    return;
                }
                match result {
                    Ok(files) => {
                        chat.add_files(&files);
                    }
                    Err(error) => chat.images.problem = Some(error),
                }
                tx.focus(super::DRAFT, false);
            });
        })
        .on_secondary_press(|s: &mut State, _, tx: &mut Tx| {
            s.home.start_chat.dismiss_picker();
            let owner = Arc::clone(&s.home.start_chat.images.owner);
            tx.read_clipboard(move |s: &mut State, content, _| {
                let chat = &mut s.home.start_chat;
                if Arc::ptr_eq(&owner, &chat.images.owner) {
                    chat.paste_images(content, true);
                }
            });
        })
}

pub(super) fn input(input: El, enabled: bool) -> El {
    if !enabled {
        return input;
    }
    input.on_input_paste(|s: &mut State, content, _| s.home.start_chat.paste_images(content, false))
}

pub(super) fn drop_target(face: El, enabled: bool) -> El {
    if !enabled {
        return face;
    }
    face.on_drop_files(|s: &mut State, files, _| {
        let chat = &mut s.home.start_chat;
        chat.images.hovered = false;
        chat.add_files(files);
    })
    .accepts_extensions(&IMAGE_EXTENSIONS)
    .on_drop_hover(|s: &mut State, over, _| s.home.start_chat.images.hovered = over)
}

fn chip(index: usize, held: &Held, pending: bool) -> El {
    let name = held.offer.name();
    let id = held.id.clone();
    let key = format!("new-image-{index}");
    let tile = thumbnail::tile(key.clone(), &name, held.format(), held.preview().as_ref());
    let tile = viewer::openable(tile, key, move |s| {
        (s.home.start_chat.photos().collect(), index)
    });
    if pending {
        return tile;
    }
    tile.child(
        thumbnail::remove(
            format!("remove-new-image-{index}"),
            &format!("Remove {name}"),
        )
        .on_press(move |s: &mut State| {
            let chat = &mut s.home.start_chat;
            pictures::remove(&mut chat.draft, &id);
            chat.images.problem = None;
        }),
    )
}

pub(super) fn tray(model: &Model, pending: bool) -> El {
    let mut tray = thumbnail::tray("new-chat-images");
    for (index, held) in model.shown_images().enumerate() {
        tray = tray.child(chip(index, held, pending));
    }
    tray
}
