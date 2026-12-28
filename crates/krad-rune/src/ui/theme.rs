mod colors;
mod material;

use crate::{ui::Load, State};
use krad_domain::{
    AppearanceMode, BetaSettings, EnvironmentName, EnvironmentThemes, IconSet, InterfaceScale,
    Settings, SidebarSurface, Theme, ThemeAppearance, ThemeSelection, ThemeTuning, WindowMaterial,
};
use krad_palette::{krad_palette, krad_theme, settled_palette, theme_library, Palette};
use rune::{ColorScheme, Cx, El, Provided, Tx};
use std::sync::Arc;

pub(crate) use colors::{color, icon_set, is_light, on_accent, overlay, syntax, wash};
pub(crate) use material::background;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Source {
    mode: AppearanceMode,
    arcade: krad_domain::Visibility,
    beta: BetaSettings,
    sidebar: SidebarSurface,
    material: WindowMaterial,
    icons: IconSet,
    selection: ThemeSelection,
    overrides: EnvironmentThemes,
    tuning: ThemeTuning,
    library: Vec<Theme>,
}

impl Source {
    pub(crate) fn read(settings: &Settings) -> Self {
        let selection = settings.theme_selection(None);
        let overrides = settings.environment_themes.clone();
        let library = if selection == ThemeSelection::default() && overrides.is_empty() {
            Vec::new()
        } else {
            let builtins = theme_library(Vec::new());
            if overrides.is_empty()
                && [&selection.light, &selection.dark]
                    .iter()
                    .all(|id| builtins.iter().any(|theme| &theme.id == *id))
            {
                builtins
            } else {
                #[cfg(not(test))]
                let user = krad_store::read_user_themes();
                #[cfg(test)]
                let user = Vec::new();
                builtins.into_iter().chain(user).collect()
            }
        };
        Self {
            mode: settings.appearance,
            arcade: settings.arcade,
            beta: settings.beta,
            sidebar: settings.sidebar.surface,
            material: settings.window_material,
            icons: settings.icon_set,
            tuning: settings.theme_tuning,
            selection,
            overrides,
            library,
        }
    }

    pub(crate) fn matches(&self, settings: &Settings) -> bool {
        self.mode == settings.appearance
            && self.arcade == settings.arcade
            && self.beta == settings.beta
            && self.sidebar == settings.sidebar.surface
            && self.material == settings.window_material
            && self.icons == settings.icon_set
            && self.tuning == settings.theme_tuning
            && self.overrides == settings.environment_themes
            && self.selection == settings.theme_selection(None)
    }

    fn palette(&self, selection: &ThemeSelection, slot: ThemeAppearance) -> Palette {
        let id = selection.for_appearance(slot);
        if let Some(base) = krad_palette(id) {
            let tuning = krad_palette::PaletteTuning::from(&self.tuning);
            if tuning.is_neutral() {
                return base.clone();
            }
            return krad_palette::tune(base, tuning, slot);
        }
        let theme = self
            .library
            .iter()
            .find(|t| t.id == *id && t.appearance == slot);
        theme.map_or_else(
            || settled_palette(&krad_theme(slot), &self.tuning),
            |theme| settled_palette(theme, &self.tuning),
        )
    }

    const fn scheme(&self) -> ColorScheme {
        match self.mode {
            AppearanceMode::System => ColorScheme::System,
            AppearanceMode::Light => ColorScheme::Light,
            AppearanceMode::Dark => ColorScheme::Dark,
        }
    }
}

struct Applied {
    source: Arc<Source>,
    environment: Option<String>,
    light: Provided<colors::Paint>,
    dark: Provided<colors::Paint>,
}

#[derive(Default)]
pub(crate) struct Display {
    system_dark: std::cell::Cell<bool>,
    offline: Load<Arc<Source>>,
    applied: Option<Applied>,
}

impl Display {
    pub(crate) fn arcade_enabled(&self) -> bool {
        self.applied
            .as_ref()
            .is_none_or(|active| active.source.arcade.is_visible())
    }

    pub(crate) fn sidebar(&self) -> SidebarSurface {
        self.applied
            .as_ref()
            .map_or_else(SidebarSurface::default, |active| active.source.sidebar)
    }

    pub(crate) fn beta(&self) -> BetaSettings {
        self.applied
            .as_ref()
            .map_or_else(BetaSettings::default, |active| active.source.beta)
    }

    pub(crate) fn system_dark(&self) -> bool {
        self.system_dark.get()
    }

    pub(crate) fn scale(&self) -> f32 {
        self.applied
            .as_ref()
            .map_or_else(InterfaceScale::default, |active| {
                active.source.tuning.interface_scale
            })
            .factor()
    }

    pub(crate) fn reload(&mut self) {
        self.offline = Load::Idle;
    }

    pub(crate) fn sync(
        &mut self,
        source: Option<&Arc<Source>>,
        offline: Option<OfflineReader>,
        environment: Option<&str>,
        tx: &mut Tx,
    ) -> bool {
        let source = if let Some(read) = offline {
            if matches!(self.offline, Load::Idle) {
                self.offline.start(read);
            }
            self.offline.poll(tx);
            let Load::Ready(source) = &self.offline else {
                return false;
            };
            source
        } else {
            self.offline = Load::Idle;
            let Some(source) = source else {
                return false;
            };
            source
        };
        self.apply(&Arc::clone(source), environment, tx)
    }

    fn apply(&mut self, source: &Arc<Source>, environment: Option<&str>, tx: &mut Tx) -> bool {
        if self.applied.as_ref().is_some_and(|active| {
            Arc::ptr_eq(&active.source, source) && active.environment.as_deref() == environment
        }) {
            return false;
        }
        let key = environment.map(|name| EnvironmentName::new(name.to_owned()));
        let selection = source.overrides.selection(key.as_ref(), &source.selection);
        let paint = |slot| {
            Provided::new(colors::Paint::new(
                source.palette(&selection, slot),
                source.material,
                source.icons,
                slot == ThemeAppearance::Light,
            ))
        };
        tx.set_color_scheme(source.scheme());
        material::apply(source.material, tx);
        self.applied = Some(Applied {
            source: Arc::clone(source),
            environment: environment.map(str::to_owned),
            light: paint(ThemeAppearance::Light),
            dark: paint(ThemeAppearance::Dark),
        });
        true
    }

    pub(crate) fn view(&self, cx: &mut Cx<State>, build: impl FnOnce(&Cx<State>) -> El) -> El {
        self.system_dark.set(cx.system_dark());
        let Some(active) = &self.applied else {
            return build(cx);
        };
        let dark = match active.source.mode {
            AppearanceMode::Dark => true,
            AppearanceMode::Light => false,
            AppearanceMode::System => cx.system_dark(),
        };
        cx.provide(if dark { &active.dark } else { &active.light }, |cx| {
            build(cx)
        })
    }
}

#[cfg(test)]
mod tests;

type OfflineReader = fn() -> Result<Arc<Source>, String>;
