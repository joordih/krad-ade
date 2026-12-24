use super::{edit_settings, Model, APPEARANCE, INPUT_BORDER, TERMINAL};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    ui::tokens::{icon, ink, label, DIM, FG, SOFT},
    ui::Load,
    State,
};
use krad_domain::{FontChoice, Settings};
use rune::{col, el, row, text_input, Color, El, Family, ScrollSpec, TextEdit, TextStyle, Tx};

pub(super) const OPEN_MONO: &str = "OpenMono";
const BUNDLED_MONO: [&str; 3] = [OPEN_MONO, "JetBrains Mono", crate::FONT_FAMILIES.1];
const BUNDLED_TEXT: [&str; 1] = [crate::FONT_FAMILIES.0];
const SEARCH: &str = "font-search";
const SEARCH_PLACEHOLDER: &str = "Filter fonts…";
const EMPTY: &str = "No font matches this filter";
const LOADING: &str = "Reading installed fonts…";
const PICKER_WIDTH: f32 = 262.;
const ROW_HEIGHT: f32 = 30.;
const LIST_HEIGHT: f32 = 300.;
const CHEVRON: Mark = Mark::new(Glyph::ChevronDown, "m2.5 4 2.5 2.5L7.5 4");
const CHECK: Mark = Mark::new(Glyph::Check, "M2 5.5L4.2 7.7L8.5 3");
const CHECK_SIZE: f32 = 10.;
const MENU_FILL: u32 = 0x1c_1c1c;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Zone {
    Interface,
    Code,
    Terminal,
}

impl Zone {
    pub(super) const fn key(self) -> &'static str {
        match self {
            Self::Interface => "pref-ui-font",
            Self::Code => "pref-code-font",
            Self::Terminal => "pref-terminal-font",
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Interface => "UI font",
            Self::Code => "Code font",
            Self::Terminal => "Terminal font",
        }
    }

    const fn fallback(self) -> &'static str {
        match self {
            Self::Interface => crate::FONT_FAMILIES.0,
            Self::Code | Self::Terminal => crate::FONT_FAMILIES.1,
        }
    }

    const fn choice(self, settings: &Settings) -> &FontChoice {
        match self {
            Self::Interface => &settings.interface_font,
            Self::Code => &settings.editor_font,
            Self::Terminal => &settings.terminal_font,
        }
    }

    const fn choice_mut(self, settings: &mut Settings) -> &mut FontChoice {
        match self {
            Self::Interface => &mut settings.interface_font,
            Self::Code => &mut settings.editor_font,
            Self::Terminal => &mut settings.terminal_font,
        }
    }

    const fn bundled(self) -> &'static [&'static str] {
        match self {
            Self::Interface => &BUNDLED_TEXT,
            Self::Code | Self::Terminal => &BUNDLED_MONO,
        }
    }

    const fn is_mono(self) -> bool {
        !matches!(self, Self::Interface)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Installed {
    pub(super) name: String,
    pub(super) is_mono: bool,
}

#[derive(Default)]
pub(super) struct Picker {
    installed: Load<Vec<Installed>>,
    open: Option<Zone>,
    query: TextEdit,
}

impl Picker {
    fn families(&self, zone: Zone) -> Vec<&str> {
        let bundled = zone.bundled().iter().copied();
        let installed = match &self.installed {
            Load::Ready(installed) => installed.as_slice(),
            _ => &[],
        };
        let query = self.query.text.trim().to_lowercase();
        bundled
            .chain(
                installed
                    .iter()
                    .filter(|family| family.is_mono == zone.is_mono())
                    .map(|family| family.name.as_str())
                    .filter(|name| !zone.bundled().contains(name)),
            )
            .filter(|name| name.to_lowercase().contains(&query))
            .collect()
    }

    #[cfg(test)]
    pub(super) fn loaded(installed: Vec<Installed>) -> Self {
        Self {
            installed: Load::Ready(installed),
            ..Self::default()
        }
    }
}

fn read_installed() -> Vec<Installed> {
    rune::text::installed_families()
        .iter()
        .map(|family| Installed {
            name: family.name().to_owned(),
            is_mono: family.monospace(),
        })
        .collect()
}

impl Model {
    pub(crate) fn poll_fonts(&mut self, tx: &mut Tx) -> bool {
        if matches!(self.fonts.installed, Load::Idle)
            && matches!(self.current_section(), Some(APPEARANCE | TERMINAL))
        {
            self.fonts.installed.start(|| Ok(read_installed()));
        }
        self.fonts.installed.poll(tx)
    }

    pub(super) fn choose_font(&mut self, zone: Zone, family: Option<String>) {
        self.close_fonts();
        self.mutate(|settings| zone.choice_mut(settings).family = family);
    }

    fn close_fonts(&mut self) {
        self.fonts.open = None;
        self.fonts.query = TextEdit::default();
    }
}

fn face(name: &str) -> TextStyle {
    let style = TextStyle::new(13., 400.);
    Family::try_intern(name).map_or(style, |family| style.family(family))
}

pub(super) fn picker_button(
    m: &Model,
    key: &'static str,
    title: &str,
    shown: &str,
    value: El,
    open: bool,
) -> El {
    let button = row()
        .key(key)
        .label(format!("{title}: {shown}"))
        .role("button")
        .expanded(open)
        .size(PICKER_WIDTH, 36.)
        .px(11.)
        .gap(8.)
        .center_y()
        .radius(6.)
        .border(1., crate::ui::theme::overlay(INPUT_BORDER))
        .child(value.grow(1.).min_w(0.).truncate())
        .child(icon(CHEVRON, 10., DIM));
    if m.editable() {
        button
            .focusable(true)
            .press_on_return()
            .hover_fill(crate::ui::theme::wash().alpha(0.06))
    } else {
        button.aria_disabled(true)
    }
}

pub(super) fn popover(key: &'static str, anchor: &'static str) -> El {
    col()
        .key(key)
        .anchored_fit(anchor, rune::Side::Bottom, rune::Align::End, 6.)
        .raise()
        .w(PICKER_WIDTH)
        .padding(5.)
        .gap(4.)
        .radius(8.)
        .fill(ink(MENU_FILL))
        .border(1., crate::ui::theme::wash().alpha(0.1))
        .hit()
        .box_shadow(rune::Shadow {
            y: 16.,
            blur: 48.,
            spread: -6.,
            color: Color::BLACK.alpha(0.60),
            ..rune::Shadow::default()
        })
}

pub(super) fn picker_option(key: String, name: &str, selected: bool, value: El) -> El {
    let item = row()
        .key(key)
        .label(name)
        .role("option")
        .checked(selected)
        .focusable(true)
        .press_on_return()
        .h(ROW_HEIGHT)
        .px(8.)
        .gap(8.)
        .center_y()
        .radius(6.)
        .hover_fill(crate::ui::theme::wash().alpha(0.06))
        .child(value.grow(1.).min_w(0.));
    item.child(if selected {
        icon(CHECK, CHECK_SIZE, FG)
    } else {
        el().size(CHECK_SIZE, CHECK_SIZE)
    })
}

pub(super) fn control(m: &Model, zone: Zone) -> El {
    let shown = zone
        .choice(&m.settings)
        .family
        .as_deref()
        .unwrap_or(zone.fallback());
    let trigger = picker_button(
        m,
        zone.key(),
        zone.title(),
        shown,
        label(shown, 13., FG).font(face(shown)),
        m.fonts.open == Some(zone),
    );
    if !m.editable() {
        return trigger;
    }
    let trigger = trigger.on_press(move |s: &mut State, tx: &mut Tx| {
        edit_settings(s, |model| {
            model.fonts.open = Some(zone);
            model.fonts.query = TextEdit::default();
        });
        tx.focus(SEARCH, false);
    });
    if m.fonts.open != Some(zone) {
        return trigger;
    }
    row().child(trigger).child(
        menu(m, zone).modal_tx(true, move |s: &mut State, tx: &mut Tx| {
            edit_settings(s, Model::close_fonts);
            tx.focus(zone.key(), false);
        }),
    )
}

fn choice(zone: Zone, key: String, name: &str, selected: bool, family: Option<String>) -> El {
    let shown = family.as_deref().unwrap_or(zone.fallback());
    let is_drawn_in_its_face = zone.is_mono() || zone.bundled().contains(&shown);
    let mut text = label(name, 13., if selected { FG } else { SOFT });
    if is_drawn_in_its_face {
        text = text.font(face(shown));
    }
    picker_option(key, name, selected, text.truncate()).on_press(
        move |s: &mut State, tx: &mut Tx| {
            edit_settings(s, |model| model.choose_font(zone, family.clone()));
            tx.focus(zone.key(), false);
        },
    )
}

fn menu(m: &Model, zone: Zone) -> El {
    let current = zone.choice(&m.settings).family.as_deref();
    let families = m.fonts.families(zone);
    let mut list = col()
        .role("listbox")
        .label(zone.title())
        .focus_group()
        .max_h(LIST_HEIGHT)
        .scroll(ScrollSpec::default());
    if m.fonts.query.text.trim().is_empty() {
        list = list.child(choice(
            zone,
            "font-default".into(),
            &format!("Default · {}", zone.fallback()),
            current.is_none(),
            None,
        ));
    }
    if families.is_empty() {
        list = list.child(
            row()
                .h(ROW_HEIGHT)
                .px(8.)
                .center_y()
                .child(label(EMPTY, 13., DIM)),
        );
    }
    for name in families {
        list = list.child(choice(
            zone,
            format!("font-{name}"),
            name,
            current == Some(name),
            Some(name.to_owned()),
        ));
    }
    if matches!(m.fonts.installed, Load::Idle | Load::Pending(_)) {
        list = list.child(
            row()
                .h(ROW_HEIGHT)
                .px(8.)
                .center_y()
                .child(label(LOADING, 12., DIM)),
        );
    }
    popover("font-picker", zone.key())
        .child(
            row().h(ROW_HEIGHT).px(8.).center_y().child(
                text_input(&m.fonts.query, TextStyle::new(13., 400.))
                    .key(SEARCH)
                    .label(SEARCH_PLACEHOLDER)
                    .single_line()
                    .grow(1.)
                    .color(ink(FG))
                    .placeholder(SEARCH_PLACEHOLDER, ink(DIM))
                    .on_edit_opt(|s: &mut State| {
                        s.home.settings_mut().map(|model| &mut model.fonts.query)
                    }),
            ),
        )
        .child(list)
}
