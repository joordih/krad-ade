use gpui_kit::{
    div, img, px, AnyElement, AppContext as _, Context, Image, ImageFormat, IntoElement, ObjectFit,
    ParentElement, Styled, StyledImage,
};
use krad_domain::{EnvironmentName, TerminalId};
use krad_extensions::host::HostLink;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::super::disk_text::ReadError;
use super::super::EnvironmentShell;
use super::Load;
use crate::theme::SPACE_3;

const MAX_IMAGE_BYTES: u64 = 64 * 1024 * 1024;
const IMAGE_EXTENSIONS: [(&str, ImageFormat); 11] = [
    ("png", ImageFormat::Png),
    ("jpg", ImageFormat::Jpeg),
    ("jpeg", ImageFormat::Jpeg),
    ("webp", ImageFormat::Webp),
    ("gif", ImageFormat::Gif),
    ("svg", ImageFormat::Svg),
    ("bmp", ImageFormat::Bmp),
    ("tif", ImageFormat::Tiff),
    ("tiff", ImageFormat::Tiff),
    ("ico", ImageFormat::Ico),
    ("pnm", ImageFormat::Pnm),
];

pub(super) fn image_format(path: &Path) -> Option<ImageFormat> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    IMAGE_EXTENSIONS
        .iter()
        .find(|(known, _)| *known == extension)
        .map(|(_, format)| *format)
}

fn read_image(link: &HostLink, path: &Path, format: ImageFormat) -> Result<Arc<Image>, ReadError> {
    let metadata = link
        .metadata(path)
        .map_err(|error| ReadError::Io(error.to_string()))?;
    if metadata.len > MAX_IMAGE_BYTES {
        return Err(ReadError::ImageTooLarge);
    }
    let bytes = link
        .read_all(path)
        .map_err(|error| ReadError::Io(error.to_string()))?;
    Ok(Arc::new(Image::from_bytes(format, bytes)))
}

impl EnvironmentShell {
    pub(super) fn read_image_into_tab(
        link: HostLink,
        env: EnvironmentName,
        id: TerminalId,
        path: PathBuf,
        format: ImageFormat,
        cx: &mut Context<Self>,
    ) {
        let reading = cx.background_spawn(async move { read_image(&link, &path, format) });
        cx.spawn(async move |this, cx| {
            let read = reading.await;
            this.update(cx, |shell, cx| {
                if let Some(editor) = shell.editor_mut(&env, id) {
                    editor.load = match read {
                        Ok(image) => Load::Image(image),
                        Err(error) => Load::Failed(error),
                    };
                }
                cx.notify();
            })
            .unwrap_or_default();
        })
        .detach();
    }
}

pub(super) fn image_view(image: &Arc<Image>) -> AnyElement {
    div()
        .flex()
        .flex_1()
        .min_h_0()
        .size_full()
        .items_center()
        .justify_center()
        .p(px(SPACE_3))
        .overflow_hidden()
        .child(
            img(Arc::clone(image))
                .size_full()
                .object_fit(ObjectFit::ScaleDown),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_are_told_by_their_extension_in_any_case() {
        assert_eq!(
            image_format(Path::new("assets/banner.png")),
            Some(ImageFormat::Png)
        );
        assert_eq!(
            image_format(Path::new("photo.JPEG")),
            Some(ImageFormat::Jpeg)
        );
        assert_eq!(image_format(Path::new("icon.svg")), Some(ImageFormat::Svg));
        assert_eq!(image_format(Path::new("src/main.rs")), None);
        assert_eq!(image_format(Path::new("Makefile")), None);
    }
}
