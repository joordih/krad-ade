use super::{mentioned, Model};
use crate::{
    features::chat::{
        format_label, pictures,
        viewer::{self, Photo, Source},
    },
    ui::thumbnail::{self, Crop, GRID, PREVIEW, TILE, WIDE},
};
use krad_domain::{ChatImage, ChatMessage, Mention};
use rune::{col, row, El, Image};
use std::rc::Rc;

const GAP: f32 = 8.;
const ATTACHED: Look = Look {
    crop: Crop::Grid,
    per_row: 4,
};
const MENTIONED: Look = Look {
    crop: Crop::Wide,
    per_row: 3,
};

#[derive(Clone, Copy)]
struct Look {
    crop: Crop,
    per_row: usize,
}

impl Look {
    fn new(count: usize, several: Self) -> Self {
        if count == 1 {
            Self {
                crop: Crop::Alone,
                ..several
            }
        } else {
            several
        }
    }
}

fn alone(natural: Option<[f32; 2]>) -> [f32; 2] {
    let [widest, height] = PREVIEW;
    let width = natural
        .filter(|[_, h]| *h > 0.)
        .map_or(height, |[w, h]| (height * w / h).clamp(TILE, widest));
    [width, height]
}

fn attached(message: &ChatMessage) -> Vec<&ChatImage> {
    message
        .mentions
        .iter()
        .filter_map(|mention| match mention {
            Mention::Image(image) => Some(image),
            Mention::Path(_) => None,
        })
        .collect()
}

fn photos(message: &ChatMessage, images: &[&ChatImage]) -> Rc<[Photo]> {
    let mut names = pictures::tokens(&message.text).map(|token| token.name);
    images
        .iter()
        .enumerate()
        .map(|(at, image)| Photo {
            name: names
                .next()
                .map_or_else(|| format!("Image {}", at + 1), str::to_owned),
            source: Source::File(image.path.clone()),
        })
        .collect()
}

fn tiles(key: &str, photos: &Rc<[Photo]>, look: Look, images: &[(Option<Image>, &str)]) -> El {
    let tile = |at: usize| {
        let (preview, format) = &images[at];
        let size = match look.crop {
            Crop::Alone => alone(preview.as_ref().and_then(Image::intrinsic_size)),
            Crop::Wide => WIDE,
            Crop::Grid | Crop::Tile => [GRID; 2],
        };
        let key = format!("{key}-{at}");
        let tile = thumbnail::tile_of(
            size,
            look.crop,
            key.clone(),
            &photos[at].name,
            format,
            preview.as_ref(),
        );
        let photos = Rc::clone(photos);
        viewer::openable(tile.shrink(), key, move |_| (Rc::clone(&photos), at))
    };
    let mut rows = col().gap(GAP);
    for start in (0..images.len()).step_by(look.per_row) {
        let end = images.len().min(start + look.per_row);
        rows = rows.child(row().gap(GAP).children((start..end).map(tile)));
    }
    rows
}

pub(super) fn shown(message: &ChatMessage, index: usize) -> Option<El> {
    let images = attached(message);
    if images.is_empty() {
        return None;
    }
    let look = Look::new(images.len(), ATTACHED);
    let previews: Vec<_> = images
        .iter()
        .map(|image| {
            (
                thumbnail::of_file(&image.path, look.crop),
                format_label(image.format),
            )
        })
        .collect();
    let photos = photos(message, &images);
    let tiles = tiles(&format!("prompt-image-{index}"), &photos, look, &previews);
    Some(tiles.key(format!("prompt-images-{index}")))
}

pub(super) fn mentioned(m: &Model, message: &ChatMessage, index: usize) -> Option<El> {
    let mut paths = m.mentioned(&message.text);
    let look = Look::new(paths.len(), MENTIONED);
    let mut previews = Vec::with_capacity(paths.len());
    paths.retain(|path| {
        let image = thumbnail::of_file(path, look.crop)
            .filter(|image| image.is_ready() && image.error().is_none());
        let is_shown = image.is_some();
        previews.extend(image.map(|image| (Some(image), "")));
        is_shown
    });
    if paths.is_empty() {
        return None;
    }
    let photos = mentioned::photos(paths).collect();
    let tiles = tiles(&format!("answer-image-{index}"), &photos, look, &previews);
    Some(tiles.key(format!("answer-images-{index}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        test_support::{press, FRAME},
        State,
    };
    use krad_domain::Speaker;
    use rune::{Env, Provided, Runtime};
    use std::{
        path::PathBuf,
        sync::Arc,
        time::{Duration, Instant},
    };

    const DEADLINE: Duration = Duration::from_secs(10);
    const POLL: Duration = Duration::from_millis(5);

    #[test]
    fn an_answer_shows_the_pictures_it_names_and_opens_them() {
        let mut state = State {
            gallery: Some(Provided::new(thumbnail::Gallery::new(Arc::new(|| {})))),
            ..State::default()
        };
        state.home.chat.folder = Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."));
        let mut rt = Runtime::new(
            state,
            |s, cx| {
                let answer = "See `assets/banner.png`, `packaging/icon/krad-ade-logo.png` \
                              and `assets/missing.png`";
                let said = [ChatMessage::new(Speaker::Assistant, answer.into())];
                let gallery = s.gallery.clone();
                let chat = |_: &mut rune::Cx<State>| {
                    crate::features::chat::view(&s.home.chat, &said, false, None, &[])
                };
                match &gallery {
                    Some(gallery) => cx.provide(gallery, chat),
                    None => chat(cx),
                }
            },
            (900., 700.),
            Env::new(true, 1.),
        );
        rt.set_system_reduced_motion(true);
        rt.frame(FRAME);
        let started = Instant::now();
        while rt.find("answer-image-0-1").is_none() {
            assert!(started.elapsed() < DEADLINE);
            std::thread::sleep(POLL);
            rt.update(|_, _| {});
            rt.frame(FRAME);
        }
        assert!(rt.find("answer-image-0-2").is_none());
        rt.settle_all();
        rt.frame(FRAME);
        press(&mut rt, "answer-image-0-1");
        assert!(rt.state.home.viewer.is_some());
    }

    #[test]
    fn a_lone_picture_keeps_its_shape_within_the_preview() {
        assert_eq!(alone(Some([400., 200.])), [384., 192.]);
        assert_eq!(alone(Some([4000., 200.])), PREVIEW);
        assert_eq!(alone(Some([10., 2000.])), [TILE, 192.]);
        assert_eq!(alone(None), [192., 192.]);
    }
}
