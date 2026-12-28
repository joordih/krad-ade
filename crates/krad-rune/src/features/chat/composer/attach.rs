use super::{pill, ComposerAction, Meta, Model, CONTROL_HEIGHT, PILL_HOVER, PLUS};
use crate::{
    features::chat::{
        pictures,
        viewer::{self, Photo, Source},
        Seat,
    },
    ui::thumbnail::{self, Crop},
    ui::tokens::{icon, label, DIM},
    State,
};
use krad_domain::{ChatImage, ImageFormat};
use krad_protocol::PastedImage;
use rune::{row, ClipboardContent, El, Tx};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

pub(crate) const IMAGE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];
const ATTACHING: &str = "Attaching…";
const IMAGE: &str = "Image";
pub(crate) const ATTACH_LABEL: &str = "Attach images";
pub(crate) const ATTACH_HELP: &str = "Choose images · Right-click to paste";
const IMAGE_FILTER: &str = "Images";
const UNSUPPORTED: &str = "Choose PNG, JPEG, GIF or WebP images.";
const REMOVE_LABEL: &str = "Remove image";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Offer {
    Pasted(PastedImage),
    File(PathBuf),
    NoClipboardImage,
}

pub(crate) fn pick_images(
    tx: &mut Tx,
    receive: impl FnOnce(&mut State, Result<Vec<PathBuf>, String>, &mut Tx) + 'static,
) {
    let options = rune::FileDialogOptions {
        title: ATTACH_LABEL.to_owned(),
        ..rune::FileDialogOptions::default()
    }
    .filter(IMAGE_FILTER, &IMAGE_EXTENSIONS)
    .confirm_label("Attach");
    tx.open_files(options, move |s: &mut State, result, tx| {
        let selection = match result {
            Ok(Some(files)) if files.iter().all(|path| is_image(path)) => Ok(files),
            Ok(Some(_)) => Err(UNSUPPORTED.to_owned()),
            Ok(None) => Ok(Vec::new()),
            Err(error) => Err(format!("Could not choose images: {error}")),
        };
        receive(s, selection, tx);
    });
}

fn is_image(path: &Path) -> bool {
    ImageFormat::try_from(path).is_ok()
}

pub(crate) const fn format_label(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "PNG",
        ImageFormat::Jpeg => "JPEG",
        ImageFormat::Gif => "GIF",
        ImageFormat::Webp => "WebP",
    }
}

pub(crate) fn pasted(content: &ClipboardContent) -> Option<Offer> {
    content.image().map(|image| {
        Offer::Pasted(PastedImage {
            format: ImageFormat::Png,
            bytes: image.png().to_vec(),
        })
    })
}

impl Offer {
    pub(crate) fn name(&self) -> String {
        let extension = match self {
            Self::File(path) => {
                return path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            }
            Self::Pasted(image) => image.format.extension(),
            Self::NoClipboardImage => ImageFormat::Png.extension(),
        };
        format!("image.{extension}")
    }
}

impl Model {
    pub(crate) fn take_offers(&mut self) -> Vec<Offer> {
        std::mem::take(&mut self.offers)
    }

    pub(crate) const fn sending(&self) -> bool {
        self.pending
    }

    fn offer_files(&mut self, files: &[PathBuf]) -> bool {
        if self.pending {
            return false;
        }
        let before = self.offers.len();
        self.offers.extend(
            files
                .iter()
                .filter(|path| is_image(path))
                .cloned()
                .map(Offer::File),
        );
        self.offers.len() > before
    }

    fn offer_paste(&mut self, content: &ClipboardContent) -> bool {
        if self.pending {
            return false;
        }
        if self.offer_files(content.files()) {
            return true;
        }
        if !content.text().is_empty() {
            return false;
        }
        pasted(content).is_some_and(|offer| {
            self.offers.push(offer);
            true
        })
    }

    fn offer_clipboard(&mut self, content: &ClipboardContent) {
        if self.pending || self.offer_files(content.files()) {
            return;
        }
        self.offers
            .push(pasted(content).unwrap_or(Offer::NoClipboardImage));
    }
}

const fn has_tray(meta: &Meta<'_>) -> bool {
    !meta.images.is_empty() || meta.attaching > 0
}

pub(super) const fn tray_height(meta: &Meta<'_>) -> f32 {
    if has_tray(meta) {
        thumbnail::TRAY_HEIGHT
    } else {
        0.
    }
}

pub(super) fn paste(seat: Seat, s: &mut State, content: &ClipboardContent) -> bool {
    seat.chat_mut(s).offer_paste(content)
}

pub(super) fn drop_files(seat: Seat, s: &mut State, files: &[PathBuf]) {
    seat.chat_mut(s).drop_over = false;
    seat.chat_mut(s).offer_files(files);
}

pub(super) fn drop_hover(seat: Seat, s: &mut State, over: bool) {
    seat.chat_mut(s).drop_over = over;
}

pub(super) fn attach_button(m: &Model) -> El {
    let seat = m.seat;
    let button = row()
        .key(seat.key("chat-attach"))
        .label(ATTACH_LABEL)
        .help(ATTACH_HELP)
        .role("button")
        .size(CONTROL_HEIGHT, CONTROL_HEIGHT)
        .radius(6.)
        .center()
        .child(icon(PLUS, 16., DIM));
    let button = pill(button);
    if m.pending {
        return button;
    }
    button
        .focusable(true)
        .hover_fill(crate::ui::theme::wash().alpha(PILL_HOVER))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            seat.chat_mut(s).close_popovers();
            let owner = Arc::clone(&seat.chat(s).attachment_owner);
            pick_images(tx, move |s, result, tx| {
                let chat = seat.chat_mut(s);
                if !Arc::ptr_eq(&owner, &chat.attachment_owner) || chat.pending {
                    return;
                }
                match result {
                    Ok(files) => {
                        chat.offer_files(&files);
                    }
                    Err(error) => {
                        chat.pending_action = Some(ComposerAction::AttachmentError(error));
                    }
                }
                tx.focus(seat.key(super::DRAFT), false);
            });
        })
        .on_secondary_press(move |s: &mut State, _, tx: &mut Tx| {
            seat.chat_mut(s).close_popovers();
            let owner = Arc::clone(&seat.chat(s).attachment_owner);
            tx.read_clipboard(move |s: &mut State, content, _| {
                if Arc::ptr_eq(&owner, &seat.chat(s).attachment_owner) {
                    seat.chat_mut(s).offer_clipboard(content);
                }
            });
        })
}

fn image_name(m: &Model, index: usize, image: &ChatImage) -> String {
    pictures::name(&m.draft, &image.path.to_string_lossy())
        .map_or_else(|| format!("{IMAGE} {}", index + 1), str::to_owned)
}

fn chip(m: &Model, index: usize, image: &ChatImage, photos: &Rc<[Photo]>) -> El {
    let id = image.path.to_string_lossy().into_owned();
    let key = format!("chat-image-{index}");
    let tile = thumbnail::tile(
        key.clone(),
        &photos[index].name,
        format_label(image.format),
        thumbnail::of_file(&image.path, Crop::Tile).as_ref(),
    );
    let photos = Rc::clone(photos);
    let tile = viewer::openable(tile, key, move |_| (Rc::clone(&photos), index));
    if m.pending {
        return tile;
    }
    let seat = m.seat;
    tile.child(
        thumbnail::remove(format!("chat-image-remove-{index}"), REMOVE_LABEL).on_press(
            move |s: &mut State| {
                pictures::remove(&mut seat.chat_mut(s).draft, &id);
            },
        ),
    )
}

pub(super) fn tray(m: &Model, meta: &Meta<'_>) -> Option<El> {
    if !has_tray(meta) {
        return None;
    }
    let photos: Rc<[Photo]> = meta
        .images
        .iter()
        .enumerate()
        .map(|(index, image)| Photo {
            name: image_name(m, index, image),
            source: Source::File(image.path.clone()),
        })
        .collect();
    let mut tray = thumbnail::tray("chat-images");
    for (index, image) in meta.images.iter().enumerate() {
        tray = tray.child(chip(m, index, image, &photos));
    }
    if meta.attaching > 0 {
        tray = tray.child(label(ATTACHING, 12., DIM).key("chat-image-attaching"));
    }
    Some(tray)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        features::chat::{
            composer::{Readiness, DRAFT},
            view_with_meta,
        },
        test_support::press,
    };
    use rune::{ClipboardImage, Cx, Env, Runtime};

    const WINDOW: (f32, f32) = (800., 600.);

    fn shot(number: u8) -> ChatImage {
        ChatImage {
            path: PathBuf::from(format!("{number}.png")),
            format: ImageFormat::Png,
        }
    }

    fn plain(s: &State, _: &mut Cx<State>) -> El {
        view_with_meta(&s.home.chat, &[], false, None, &[], &Meta::default())
    }

    fn attachable(s: &State, _: &mut Cx<State>) -> El {
        let meta = Meta {
            can_attach: true,
            ..Meta::default()
        };
        view_with_meta(&s.home.chat, &[], false, None, &[], &meta)
    }

    fn holding_images(s: &State, _: &mut Cx<State>) -> El {
        let images = [shot(1), shot(2)];
        let meta = Meta {
            can_attach: true,
            images: &images,
            ..Meta::default()
        };
        view_with_meta(&s.home.chat, &[], false, None, &[], &meta)
    }

    fn still_attaching(s: &State, _: &mut Cx<State>) -> El {
        let images = [shot(1)];
        let meta = Meta {
            can_attach: true,
            images: &images,
            attaching: 1,
            ..Meta::default()
        };
        view_with_meta(&s.home.chat, &[], false, None, &[], &meta)
    }

    fn runtime(view: fn(&State, &mut Cx<State>) -> El) -> Runtime<State> {
        let mut rt = Runtime::new(
            State::default(),
            view,
            WINDOW,
            Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.set_system_reduced_motion(true);
        rt.frame(0.);
        rt
    }

    fn picture() -> Option<ClipboardContent> {
        ClipboardImage::from_rgba(1, 1, &[0, 0, 0, 255])
            .map(|image| ClipboardContent::new("").with_image(image))
    }

    fn composer_point(rt: &Runtime<State>) -> Option<(f32, f32)> {
        rt.find("chat-composer")
    }

    #[test]
    fn without_effective_support_there_is_no_attach_control_or_image_intake() {
        let mut rt = runtime(plain);
        assert!(rt.find("chat-attach").is_none());
        let point = composer_point(&rt);
        rt.drop_files(vec![PathBuf::from("/shots/a.png")], point);
        press(&mut rt, DRAFT);
        if let Some(content) = picture() {
            rt.paste_content(content);
        }
        rt.frame(0.);
        assert_eq!(rt.state.home.chat.take_offers(), []);
    }

    #[test]
    fn pasting_an_image_offers_it_and_text_still_pastes_as_text() {
        let mut rt = runtime(attachable);
        press(&mut rt, DRAFT);
        let Some(content) = picture() else {
            return;
        };
        rt.paste_content(content);
        rt.frame(0.);
        let offers = rt.state.home.chat.take_offers();
        assert!(matches!(
            offers.as_slice(),
            [Offer::Pasted(image)] if image.format == ImageFormat::Png && image.bytes.starts_with(b"\x89PNG")
        ));
        assert_eq!(rt.state.home.chat.draft.text, "");

        rt.paste_content(ClipboardContent::new("caption"));
        rt.frame(0.);
        assert_eq!(rt.state.home.chat.take_offers(), []);
        assert_eq!(rt.state.home.chat.draft.text, "caption");
    }

    #[test]
    fn dropping_files_offers_only_images() {
        let mut rt = runtime(attachable);
        let point = composer_point(&rt);
        rt.drop_files(
            vec![
                PathBuf::from("/shots/a.png"),
                PathBuf::from("/notes/b.txt"),
                PathBuf::from("/shots/c.JPEG"),
            ],
            point,
        );
        rt.frame(0.);
        assert_eq!(
            rt.state.home.chat.take_offers(),
            [
                Offer::File(PathBuf::from("/shots/a.png")),
                Offer::File(PathBuf::from("/shots/c.JPEG")),
            ]
        );
        assert!(!rt.state.home.chat.drop_over);
    }

    #[test]
    fn a_pending_send_takes_no_new_images() {
        let mut model = Model {
            pending: true,
            ..Model::default()
        };
        assert!(!model.offer_files(&[PathBuf::from("/shots/a.png")]));
        if let Some(content) = picture() {
            assert!(!model.offer_paste(&content));
            model.offer_clipboard(&content);
        }
        assert_eq!(model.take_offers(), []);
    }

    #[test]
    fn the_clipboard_button_says_when_there_is_no_image() {
        let mut model = Model::default();
        model.offer_clipboard(&ClipboardContent::new("just text"));
        assert_eq!(model.take_offers(), [Offer::NoClipboardImage]);
        if let Some(content) = picture() {
            model.offer_clipboard(&content.clone());
            assert!(matches!(model.take_offers().as_slice(), [Offer::Pasted(_)]));
        }
    }

    #[test]
    fn attached_images_show_as_removable_chips_and_can_be_sent_alone() {
        let mut rt = runtime(holding_images);
        assert!(rt.find("chat-images").is_some());
        assert!(rt.find("chat-image-1").is_some());
        rt.update(|s, _| s.home.chat.place_picture(None, "1.png", "shot.png"));
        rt.update(|s, _| {
            s.gallery = Some(rune::Provided::new(thumbnail::Gallery::new(Arc::new(
                || {},
            ))));
        });
        press(&mut rt, "chat-image-1");
        assert!(rt.state.home.viewer.take().is_some());
        press(&mut rt, "chat-image-remove-0");
        assert!(rt.state.home.viewer.is_none());
        assert_eq!(rt.state.home.chat.draft_text(), "");
        assert!(rt.state.home.chat.can_submit(Readiness {
            busy: false,
            images: true,
            attaching: false,
        }));

        let rt = runtime(still_attaching);
        assert!(rt.find("chat-image-attaching").is_some());
        assert!(!rt.state.home.chat.can_submit(Readiness {
            busy: false,
            images: true,
            attaching: true,
        }));
    }

    #[test]
    fn native_picker_queues_only_selected_images_for_the_original_chat(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut rt = runtime(attachable);
        press(&mut rt, "chat-attach");
        assert!(rt.file_dialog_multiple());
        rt.resolve_file_dialog_files(Some(vec!["one.jpeg".into(), "two.gif".into()]))?;
        rt.frame(0.);
        assert_eq!(
            rt.state.home.chat.take_offers(),
            [
                Offer::File("one.jpeg".into()),
                Offer::File("two.gif".into())
            ]
        );
        press(&mut rt, "chat-attach");
        rt.resolve_file_dialog_files(Some(vec!["image.png".into(), "notes.txt".into()]))?;
        rt.frame(0.);
        assert_eq!(
            rt.state.home.chat.take_action(),
            Some(ComposerAction::AttachmentError(UNSUPPORTED.into()))
        );
        assert_eq!(rt.state.home.chat.take_offers(), []);
        press(&mut rt, "chat-attach");
        rt.update(|s, _| s.home.chat.reset_timeline());
        rt.resolve_file_dialog_files(Some(vec!["other.png".into()]))?;
        rt.frame(0.);
        assert_eq!(rt.state.home.chat.take_offers(), []);
        Ok(())
    }
}
