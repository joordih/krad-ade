use super::{edit_settings, Model, APPEARANCE, INPUT_BORDER};
use crate::{
    ui::tokens::button,
    ui::widgets::{c, label, strip, SUB, WHITE},
    ui::Load,
    State,
};
use krad_domain::{
    AppearanceMode, Settings, Theme, ThemeAppearance, ThemeId, ThemeSelection, KRAD_DARK_THEME,
    KRAD_LIGHT_THEME,
};
use rune::{col, el, row, spacer, Color, El, Shadow, Tx};

const PAGE_SIZE: usize = 4;
const FIRST_PAGE: [&str; PAGE_SIZE] = [
    KRAD_DARK_THEME,
    "krad-dusk",
    "krad-forest",
    KRAD_LIGHT_THEME,
];
const THEME_INSET: f32 = 3.;
const ACCENT_RING: u32 = 0xa2_bc_ff;
const PREVIOUS: &str = "Previous themes";
const NEXT: &str = "Next themes";

#[derive(Default)]
pub(super) struct Browser {
    library: Load<Vec<Theme>>,
    page: Option<usize>,
}

pub(super) fn library(user: Vec<Theme>) -> Vec<Theme> {
    let mut themes = krad_palette::theme_library(user);
    let mut seen = std::collections::HashSet::new();
    themes.retain(|theme| seen.insert(theme.id.clone()));
    themes.sort_by_key(|theme| {
        FIRST_PAGE
            .iter()
            .position(|&id| id == theme.id.0)
            .unwrap_or(PAGE_SIZE)
    });
    themes
}

impl Model {
    pub(crate) fn poll_themes(&mut self, tx: &mut Tx) -> bool {
        if matches!(self.themes.library, Load::Idle) && self.current_section() == Some(APPEARANCE) {
            self.themes.library.start(|| {
                #[cfg(not(test))]
                let user = krad_store::read_user_themes();
                #[cfg(test)]
                let user = Vec::new();
                Ok(library(user))
            });
        }
        self.themes.library.poll(tx)
    }

    pub(super) fn apply_theme(&mut self, slot: ThemeAppearance, id: ThemeId) {
        self.mutate(|settings| {
            settings.appearance = match slot {
                ThemeAppearance::Light => AppearanceMode::Light,
                ThemeAppearance::Dark => AppearanceMode::Dark,
            };
            settings
                .themes
                .get_or_insert_with(ThemeSelection::default)
                .set(slot, id);
        });
    }
}

fn selected(settings: &Settings) -> ThemeId {
    let themes = settings.theme_selection(None);
    match settings.appearance {
        AppearanceMode::Light => themes.light,
        AppearanceMode::System if crate::ui::theme::is_light() => themes.light,
        AppearanceMode::Dark | AppearanceMode::System => themes.dark,
    }
}

fn swatch(theme: &Theme, model: &Model, active: bool) -> El {
    let palette = krad_palette::settled_palette(theme, &model.settings.theme_tuning);
    let mut sample = col()
        .padding(10.)
        .gap(6.)
        .fill(Color::srgb(palette.bg_surface))
        .radius(6.);
    for (filled, empty, color) in [
        (0.6, 0.4, palette.text_strong),
        (0.4, 0.6, palette.accent),
        (0.75, 0.25, palette.text_muted),
    ] {
        sample = sample.child(
            row()
                .w_full()
                .child(el().grow(filled).h(8.).radius(2.).fill(Color::srgb(color)))
                .child(el().grow(empty)),
        );
    }
    let frame = col().box_shadow(Shadow {
        inset: true,
        spread: if active { 1.5 } else { 1. },
        color: if active {
            c(ACCENT_RING)
        } else {
            crate::ui::theme::overlay(INPUT_BORDER)
        },
        ..Shadow::default()
    });
    let slot = theme.appearance;
    let id = theme.id.clone();
    let tile = col()
        .grow(1.)
        .min_w(0.)
        .gap(8.)
        .key(format!("theme-{}", id.0))
        .label(theme.name.clone())
        .role("radio")
        .checked(active)
        .child(
            frame
                .h(96.)
                .padding(THEME_INSET)
                .radius(9.)
                .child(sample.h_full()),
        )
        .child(label(&theme.name, 13., if active { WHITE } else { SUB }).truncate_fade());
    if !model.editable() {
        return tile.aria_disabled(true);
    }
    tile.focusable(true).on_press(move |s: &mut State| {
        edit_settings(s, |model| model.apply_theme(slot, id.clone()));
    })
}

fn navigate(key: &'static str, text: &'static str, page: usize) -> El {
    button(key)
        .w(32.)
        .child(label(text, 16., WHITE))
        .on_press(move |s: &mut State| edit_settings(s, |m| m.themes.page = Some(page)))
}

pub(super) fn view(m: &Model) -> El {
    let themes = match &m.themes.library {
        Load::Ready(themes) => themes,
        Load::Failed(message) => return label(message, 13., SUB),
        Load::Idle | Load::Pending(_) => return label("Loading themes…", 13., SUB).h(160.),
    };
    let choice = selected(&m.settings);
    let selected = themes.iter().position(|theme| theme.id == choice);
    let pages = themes.len().div_ceil(PAGE_SIZE).max(1);
    let page = m
        .themes
        .page
        .unwrap_or_else(|| selected.unwrap_or_default() / PAGE_SIZE)
        .min(pages - 1);
    let name = selected.map_or(choice.0.as_str(), |i| themes[i].name.as_str());
    let toolbar = strip(6.)
        .child(label(name, 13., SUB).min_w(0.).shrink().truncate_fade())
        .child(spacer())
        .child(navigate(PREVIOUS, "‹", (page + pages - 1) % pages))
        .child(label(&format!("{} / {pages}", page + 1), 13., SUB))
        .child(navigate(NEXT, "›", (page + 1) % pages));
    let mut swatches = row().gap(12.).mb(16.).role("radiogroup").label("Themes");
    for i in page * PAGE_SIZE..(page + 1) * PAGE_SIZE {
        swatches = swatches.child(themes.get(i).map_or_else(
            || el().grow(1.),
            |theme| swatch(theme, m, Some(i) == selected),
        ));
    }
    col().gap(6.).child(toolbar).child(swatches)
}

#[cfg(test)]
impl Browser {
    pub(super) fn loaded() -> Self {
        Self {
            library: Load::Ready(library(Vec::new())),
            page: None,
        }
    }
}
