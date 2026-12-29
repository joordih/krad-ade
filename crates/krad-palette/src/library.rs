use krad_domain::{
    AppearanceMode, InterfaceColors, Settings, SyntaxColors, TerminalColors, Theme,
    ThemeAppearance, ThemeColor, ThemeId, KRAD_DARK_THEME, KRAD_LIGHT_THEME,
};

use crate::builtin::{DARK, LIGHT};
use crate::palette::Palette;

const KRAD_LIGHT_NAME: &str = "Krad Light";
const KRAD_DARK_NAME: &str = "Krad Dark";
const SELECTION_MIX: f32 = 0.7;
const COMMENT: usize = 8;
const RED: usize = 1;
const GREEN: usize = 2;
const YELLOW: usize = 3;
const BLUE: usize = 4;
const MAGENTA: usize = 5;
const CYAN: usize = 6;
const BRIGHT_BLUE: usize = 12;

const SHIPPED_THEMES: [&str; 26] = [
    include_str!("../../../assets/themes/builtin/xcode-light.json"),
    include_str!("../../../assets/themes/builtin/xcode-dark.json"),
    include_str!("../../../assets/themes/builtin/krad-paper.json"),
    include_str!("../../../assets/themes/builtin/krad-dusk.json"),
    include_str!("../../../assets/themes/builtin/krad-forest.json"),
    include_str!("../../../assets/themes/builtin/opencode-dark.json"),
    include_str!("../../../assets/themes/library/ayu-dark.json"),
    include_str!("../../../assets/themes/library/ayu-light.json"),
    include_str!("../../../assets/themes/library/ayu-mirage.json"),
    include_str!("../../../assets/themes/library/catppuccin-frappe.json"),
    include_str!("../../../assets/themes/library/catppuccin-latte.json"),
    include_str!("../../../assets/themes/library/catppuccin-macchiato.json"),
    include_str!("../../../assets/themes/library/catppuccin-mocha.json"),
    include_str!("../../../assets/themes/library/dracula.json"),
    include_str!("../../../assets/themes/library/github-dark-default.json"),
    include_str!("../../../assets/themes/library/github-light-default.json"),
    include_str!("../../../assets/themes/library/gruvbox-dark-medium.json"),
    include_str!("../../../assets/themes/library/gruvbox-light-medium.json"),
    include_str!("../../../assets/themes/library/night-owl-light.json"),
    include_str!("../../../assets/themes/library/night-owl.json"),
    include_str!("../../../assets/themes/library/nord.json"),
    include_str!("../../../assets/themes/library/one-dark-pro.json"),
    include_str!("../../../assets/themes/library/solarized-dark.json"),
    include_str!("../../../assets/themes/library/solarized-light.json"),
    include_str!("../../../assets/themes/library/tokyo-night-light.json"),
    include_str!("../../../assets/themes/library/tokyo-night.json"),
];

fn krad_theme_of(palette: &Palette, appearance: ThemeAppearance) -> Theme {
    let color = ThemeColor;
    let ansi = palette.ansi.map(ThemeColor);
    let foreground = color(palette.text_strong);
    let surface = color(palette.bg_surface);
    let (id, name) = match appearance {
        ThemeAppearance::Light => (KRAD_LIGHT_THEME, KRAD_LIGHT_NAME),
        ThemeAppearance::Dark => (KRAD_DARK_THEME, KRAD_DARK_NAME),
    };
    Theme {
        id: ThemeId(id.to_owned()),
        name: name.to_owned(),
        appearance,
        credit: None,
        interface: InterfaceColors {
            background: color(palette.backdrop_from),
            surface,
            panel: color(palette.bg_panel),
            text: foreground,
            muted_text: color(palette.text_muted),
            accent: color(palette.accent),
            on_accent: color(palette.on_accent),
            success: color(palette.success_fg),
            warning: color(palette.warning_fg),
            error: color(palette.error_fg),
            info: color(palette.info_fg),
        },
        terminal: TerminalColors {
            background: surface,
            foreground,
            cursor: color(palette.accent),
            selection: color(palette.accent).mix(surface, SELECTION_MIX),
            ansi,
        },
        syntax: SyntaxColors {
            comment: ansi[COMMENT],
            keyword: ansi[MAGENTA],
            string: ansi[GREEN],
            escape: ansi[CYAN],
            number: ansi[YELLOW],
            constant: ansi[YELLOW],
            attribute: ansi[YELLOW],
            type_name: ansi[CYAN],
            operator: ansi[CYAN],
            function: ansi[BLUE],
            property: ansi[BRIGHT_BLUE],
            tag: ansi[RED],
            variable: foreground,
            punctuation: foreground,
        },
    }
}

fn shipped_themes() -> impl Iterator<Item = Theme> {
    SHIPPED_THEMES.iter().filter_map(|json| {
        json.parse::<Theme>()
            .inspect_err(|error| tracing::warn!(%error, "a shipped theme could not be read"))
            .ok()
    })
}

#[must_use]
pub fn krad_theme(appearance: ThemeAppearance) -> Theme {
    match appearance {
        ThemeAppearance::Light => krad_theme_of(&LIGHT, appearance),
        ThemeAppearance::Dark => krad_theme_of(&DARK, appearance),
    }
}

#[must_use]
pub fn krad_palette(id: &ThemeId) -> Option<&'static Palette> {
    match id.0.as_str() {
        KRAD_LIGHT_THEME => Some(&LIGHT),
        KRAD_DARK_THEME => Some(&DARK),
        _ => None,
    }
}

#[must_use]
pub fn theme_library(user: Vec<Theme>) -> Vec<Theme> {
    [
        krad_theme(ThemeAppearance::Light),
        krad_theme(ThemeAppearance::Dark),
    ]
    .into_iter()
    .chain(shipped_themes())
    .chain(user)
    .collect()
}

#[must_use]
pub fn personal_themes(built_in: &[Theme], user: Vec<Theme>) -> Vec<Theme> {
    let mut personal: Vec<Theme> = Vec::with_capacity(user.len());
    for theme in user {
        let taken = built_in
            .iter()
            .chain(&personal)
            .any(|known| known.id == theme.id);
        if !taken {
            personal.push(theme);
        }
    }
    personal
}

pub(crate) fn selected_theme<'a>(
    settings: &Settings,
    library: impl IntoIterator<Item = &'a Theme>,
    appearance: ThemeAppearance,
) -> Option<&'a Theme> {
    let selection = settings.theme_selection(None);
    let wanted = selection.for_appearance(appearance);
    library.into_iter().find(|theme| &theme.id == wanted)
}

#[must_use]
pub fn active_theme<'a>(
    settings: &Settings,
    library: &(impl IntoIterator<Item = &'a Theme> + Clone),
) -> Option<ThemeId> {
    let selected = |appearance| {
        selected_theme(settings, library.clone(), appearance)
            .map_or_else(|| krad_theme(appearance).id, |theme| theme.id.clone())
    };
    match settings.appearance {
        AppearanceMode::Light => Some(selected(ThemeAppearance::Light)),
        AppearanceMode::Dark => Some(selected(ThemeAppearance::Dark)),
        AppearanceMode::System => {
            let light = selected(ThemeAppearance::Light);
            (light == selected(ThemeAppearance::Dark)).then_some(light)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::ThemeSelection;

    const MINE: &str = "mine";
    const SHIPPED: &str = "dracula";

    fn named(id: &str, name: &str) -> Theme {
        Theme {
            id: ThemeId(id.to_owned()),
            name: name.to_owned(),
            ..krad_theme(ThemeAppearance::Dark)
        }
    }

    fn settings(appearance: AppearanceMode, light: &str, dark: &str) -> Settings {
        Settings {
            appearance,
            themes: Some(ThemeSelection {
                light: ThemeId(light.to_owned()),
                dark: ThemeId(dark.to_owned()),
            }),
            ..Settings::default()
        }
    }

    #[test]
    fn personal_themes_leave_out_the_ids_the_library_resolves_to_another_theme() {
        let personal = personal_themes(
            &theme_library(Vec::new()),
            vec![
                named(MINE, "First"),
                named(MINE, "Second"),
                named(SHIPPED, "Shadowed"),
                named(KRAD_DARK_THEME, "Shadowed too"),
            ],
        );
        assert_eq!(personal, [named(MINE, "First")]);
    }

    #[test]
    fn the_active_theme_follows_the_appearance_and_falls_back_like_the_palette() {
        let library = theme_library(vec![named(MINE, "Mine")]);
        let active = |appearance, light, dark| {
            active_theme(&settings(appearance, light, dark), &library.iter()).map(|id| id.0)
        };
        let cases = [
            (AppearanceMode::Light, SHIPPED, MINE, Some(SHIPPED)),
            (AppearanceMode::Dark, SHIPPED, MINE, Some(MINE)),
            (AppearanceMode::Dark, MINE, "gone", Some(KRAD_DARK_THEME)),
            (AppearanceMode::Light, "gone", MINE, Some(KRAD_LIGHT_THEME)),
            (AppearanceMode::System, SHIPPED, MINE, None),
            (AppearanceMode::System, MINE, MINE, Some(MINE)),
        ];
        for (appearance, light, dark, expected) in cases {
            assert_eq!(active(appearance, light, dark).as_deref(), expected);
        }
    }

    const OWN_THEME_PREFIXES: [&str; 2] = ["xcode", "krad"];

    #[test]
    fn every_shipped_theme_reads_and_has_its_own_id() {
        let themes: Vec<Theme> = shipped_themes().collect();
        assert_eq!(themes.len(), SHIPPED_THEMES.len());
        let mut ids: Vec<&str> = themes.iter().map(|theme| theme.id.0.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), themes.len());
        assert!(themes
            .iter()
            .filter(|theme| !OWN_THEME_PREFIXES
                .iter()
                .any(|prefix| theme.id.0.starts_with(prefix)))
            .all(|theme| theme.credit.is_some()));
    }
}
