use crate::{
    features::chat::{
        format_label, pictures,
        viewer::{self, Photo, Source},
    },
    ui::thumbnail::{self, Crop, GRID, PREVIEW, TILE},
};
use krad_domain::{ChatImage, ChatMessage, Mention};
use rune::{col, row, El, Image};
use std::rc::Rc;

const GAP: f32 = 8.;
const PER_ROW: usize = 4;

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

pub(super) fn shown(message: &ChatMessage, index: usize) -> Option<El> {
    let images = attached(message);
    if images.is_empty() {
        return None;
    }
    let photos = photos(message, &images);
    let tile = |at: usize| {
        let crop = if images.len() == 1 {
            Crop::Alone
        } else {
            Crop::Grid
        };
        let preview = thumbnail::of_file(&images[at].path, crop);
        let size = match crop {
            Crop::Alone => alone(preview.as_ref().and_then(Image::intrinsic_size)),
            _ => [GRID; 2],
        };
        let key = format!("prompt-image-{index}-{at}");
        let tile = thumbnail::tile_of(
            size,
            crop,
            key.clone(),
            &photos[at].name,
            format_label(images[at].format),
            preview.as_ref(),
        );
        let photos = Rc::clone(&photos);
        viewer::openable(tile.shrink(), key, move |_| (Rc::clone(&photos), at))
    };
    let mut rows = col().key(format!("prompt-images-{index}")).gap(GAP);
    for start in (0..images.len()).step_by(PER_ROW) {
        let end = images.len().min(start + PER_ROW);
        rows = rows.child(row().gap(GAP).children((start..end).map(tile)));
    }
    Some(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lone_picture_keeps_its_shape_within_the_preview() {
        assert_eq!(alone(Some([400., 200.])), [384., 192.]);
        assert_eq!(alone(Some([4000., 200.])), PREVIEW);
        assert_eq!(alone(Some([10., 2000.])), [TILE, 192.]);
        assert_eq!(alone(None), [192., 192.]);
    }
}
