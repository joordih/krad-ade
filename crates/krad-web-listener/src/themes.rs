use krad_domain::{Settings, Theme, ThemeId};
use krad_palette::{active_theme, personal_themes, theme_library};
use serde::Serialize;
use std::sync::LazyLock;

const CATALOG_VERSION: u32 = 1;

static BUILT_IN: LazyLock<Vec<Theme>> = LazyLock::new(|| theme_library(Vec::new()));

#[derive(Serialize)]
pub(crate) struct ThemeCatalog {
    version: u32,
    active: Option<ThemeId>,
    themes: Vec<Theme>,
}

impl ThemeCatalog {
    pub(crate) fn new(settings: &Settings, user: Vec<Theme>) -> Self {
        let themes = personal_themes(&BUILT_IN, user);
        Self {
            version: CATALOG_VERSION,
            active: active_theme(settings, &BUILT_IN.iter().chain(&themes)),
            themes,
        }
    }
}
