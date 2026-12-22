use super::{item, menu_surface, switcher, ui, Model, Page, State, INK, MUTED, SECONDARY};
use crate::ui::tokens::icon;
use rune::{el, spacer, Current, El, ScrollSpec, Tx};

const WIDTH: f32 = 220.;
const INSET: f32 = 6.;
const HOME: &str = "M2 7 8 2l6 5v7h-4V9H6v5H2Z";
const SESSIONS: &str = "M2 2h12v9H7l-4 3v-3H2zM5 5h6M5 8h4";
const NOTES: &str = "M3 2h10v9l-3 3H3zM10 14v-3h3M6 5h4M6 8h3";
const REVIEW: &str = "M6 2h8v12H2V2h4M5 8l2 2 4-4";
const VARIANTS: &str = "M4 13V3M4 11c0-5 8-1 8-7M9 6l3-3 3 3M2 5l2-2 2 2";
const KRADDIES: &str = "M2 5h12v8H2zM8 5V2M5 8v2M11 8v2M1 8v2M15 8v2";
const AUTOMATIONS: &str = "M9 1 3 9h4l-1 6 7-9H9z";
const CHECK: &str = "M3 8l3 3 7-7";

const VIEWS: &[(&str, Page, &str, &str)] = &[
    ("Home", Page::NewChat, HOME, "⌘N"),
    ("Sessions", Page::Session, SESSIONS, ""),
    ("Notes", Page::Notes, NOTES, ""),
    ("Review", Page::Review, REVIEW, ""),
    ("Variants", Page::Variants, VARIANTS, ""),
    ("Kraddies", Page::Kraddie, KRADDIES, ""),
    ("Automations", Page::Automations, AUTOMATIONS, ""),
    (
        "Settings",
        Page::Settings,
        "",
        crate::features::palette::settings_hint(rune::KeyPlatform::current()),
    ),
];

pub(in crate::shell) fn focus_active(page: Page, tx: &mut Tx) {
    let page = if page == Page::Editor {
        Page::Session
    } else {
        page
    };
    if let Some((name, ..)) = VIEWS
        .iter()
        .filter(|(_, page, ..)| page.available())
        .find(|(_, candidate, ..)| *candidate == page)
    {
        tx.focus(format!("view-{name}"), false);
    }
}

pub(super) fn popup(m: &Model, width: f32, height: f32, left: f32) -> El {
    let w = WIDTH.min((width - 2. * INSET).max(0.));
    let x = left.min((width - w - INSET).max(0.));
    let mut menu = menu_surface()
        .key("view-choices")
        .role("menu")
        .label("Change view")
        .focus_group()
        .focus_group_wrap(true)
        .no_focus_follows()
        .absolute(x, 0.)
        .w(w)
        .max_h(height)
        .padding(INSET)
        .gap(2.)
        .scroll(ScrollSpec::default());
    for &(name, page, glyph, shortcut) in VIEWS.iter().filter(|(_, page, ..)| page.available()) {
        if matches!(page, Page::Notes | Page::Kraddie | Page::Settings) {
            menu = menu.child(
                el().h(1.)
                    .my(4.)
                    .mx(6.)
                    .fill(crate::ui::theme::wash().alpha(0.10)),
            );
        }
        let active = page == m.page;
        let glyph = if page == Page::Settings {
            rune::icon(&ui::SETTINGS, 16.).color(crate::ui::theme::color(SECONDARY))
        } else {
            icon(glyph, 16., if active { INK } else { SECONDARY })
        };
        let mut entry = item(active)
            .key(format!("view-{name}"))
            .role("menuitem")
            .label(name)
            .press_on_return()
            .child(glyph)
            .child(ui::label(name, INK))
            .child(spacer());
        if active {
            entry = entry.current(Current::Page).child(icon(CHECK, 16., INK));
        } else if !shortcut.is_empty() {
            entry = entry.child(ui::label(shortcut, MUTED));
        }
        menu = menu.child(entry.on_press(move |s: &mut State, tx: &mut Tx| {
            s.home.choose_view(page, tx);
        }));
    }
    menu = menu.child(
        item(false)
            .key("view-Usage")
            .role("menuitem")
            .label("Usage")
            .press_on_return()
            .child(
                rune::icon(&super::super::usage::ICON, 16.)
                    .color(crate::ui::theme::color(SECONDARY)),
            )
            .child(ui::label("Usage", INK))
            .on_press(|s: &mut State| s.home.toggle_usage()),
    );
    switcher::overlay_menu(menu, width, height)
}
