use super::Kind;
use krad_domain::{FileIconTheme, FolderKind, IconPaletteId, IconPalettes};
use rune::{el, icon, El, OwnedIcon};
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;

mod embedded {
    include!("../../../../../../assets/file-icons/embedded.rs");
}

const SIZE: f32 = 16.;
const THEME: &str = include_str!("../../../../../../assets/file-icons/theme.json");
const PALETTES: &str = include_str!("../../../../../../assets/file-icons/palettes.json");

#[derive(Default)]
pub(in crate::features::editor) struct Icons {
    theme: OnceCell<Option<FileIconTheme>>,
    colors: OnceCell<Option<IconPalettes>>,
    cache: RefCell<HashMap<(IconPaletteId, &'static str), OwnedIcon>>,
}

impl Icons {
    fn resolve(&self, name: &str, kind: Kind, palette: IconPaletteId) -> Option<OwnedIcon> {
        let theme = self.theme.get_or_init(|| THEME.parse().ok()).as_ref()?;
        let key = match kind {
            Kind::File => theme.file_icon(name),
            Kind::Closed | Kind::Open => {
                theme.folder_icon(name, FolderKind::Plain, kind == Kind::Open)
            }
        };
        let index = embedded::ICONS
            .binary_search_by_key(&key, |(id, _)| *id)
            .ok()?;
        let (id, svg) = embedded::ICONS[index];
        let mut cache = self.cache.borrow_mut();
        let image = cache.entry((palette, id)).or_insert_with(|| {
            let colors = self.colors.get_or_init(|| PALETTES.parse().ok());
            let body = colors
                .as_ref()
                .map_or_else(|| svg.to_owned(), |colors| colors.recolor(svg, palette));
            OwnedIcon::svg(id, body)
        });
        Some(image.clone())
    }

    pub(super) fn view(&self, name: &str, kind: Kind, palette: IconPaletteId) -> El {
        self.resolve(name, kind, palette)
            .map_or_else(|| el().size(SIZE, SIZE), |image| icon(image, SIZE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_follow_extension_folder_state_and_palette_and_reuse_visible_glyphs(
    ) -> Result<(), &'static str> {
        assert!(embedded::ICONS.windows(2).all(|pair| pair[0].0 < pair[1].0));
        let icons = Icons::default();
        let resolve = |name, kind| {
            icons
                .resolve(name, kind, IconPaletteId::Base)
                .ok_or("missing icon")
        };
        let rust = resolve("main.rs", Kind::File)?;
        assert_eq!(rust.name(), "rust");
        assert_eq!(rust.id(), resolve("lib.rs", Kind::File)?.id());
        assert_eq!(icons.cache.borrow().len(), 1);
        assert_ne!(
            rust.id(),
            icons
                .resolve("main.rs", Kind::File, IconPaletteId::Light)
                .ok_or("light")?
                .id()
        );
        assert_ne!(
            resolve("src", Kind::Closed)?.name(),
            resolve("src", Kind::Open)?.name()
        );
        assert_eq!(resolve("other.unknown", Kind::File)?.name(), "_file");
        Ok(())
    }
}
