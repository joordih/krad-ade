use super::{caption, item, Model};
use crate::{
    shell::sidebar::badge,
    ui::theme::overlay,
    ui::{INK, SECONDARY},
    Page, State,
};
use rune::{col, el, El, ScrollSpec};
use std::rc::Rc;

const WIDTH: f32 = 300.;
const ROW: f32 = 36.;
const MAX_ROWS: usize = 9;
const INSET: f32 = 6.;

fn entry(m: &Model, group: usize, index: usize) -> El {
    let Some(project) = m.environment().and_then(|env| env.groups.get(group)) else {
        return el();
    };
    let Some(session) = project.sessions.get(index) else {
        return el();
    };
    let active = matches!(m.page, Page::Session | Page::Editor)
        && m.group == group
        && m.selected() == Some(index);
    let mut button = item(active)
        .role("option")
        .checked(active)
        .press_on_return()
        .label(format!("{} · {}", session.title, project.name))
        .h(ROW)
        .child(badge(&project.name))
        .child(
            caption(&session.title, INK)
                .grow(1.)
                .min_w(0.)
                .shrink()
                .truncate(),
        )
        .child(
            caption(&project.name, SECONDARY)
                .max_w(108.)
                .min_w(0.)
                .shrink()
                .truncate(),
        )
        .on_press(move |s: &mut State| s.home.open_in_group(group, index));
    if active {
        button = button.child(caption("✓", INK));
    }
    button
}

pub(super) fn popup(m: &Model, width: f32, height: f32, left: f32) -> El {
    let mut count = 0;
    let ends: Rc<[usize]> = m
        .environment()
        .into_iter()
        .flat_map(|env| &env.groups)
        .map(|group| {
            count += group.sessions.len();
            count
        })
        .collect();
    let w = WIDTH.min((width - 2. * INSET).max(0.));
    let x = left.min((width - w - INSET).max(0.));
    let h =
        ROW * f32::from(u16::try_from(count.clamp(1, MAX_ROWS)).unwrap_or(1)) + 2. * (INSET + 1.);
    let mut menu = super::menu_surface()
        .key("session-switcher")
        .absolute(x, 0.)
        .size(w, h.min(height))
        .padding(INSET)
        .scroll(ScrollSpec::default());
    if count == 0 {
        menu = menu.child(caption("No saved sessions", SECONDARY).padding(8.));
    } else {
        let list = col()
            .w_full()
            .role("listbox")
            .label("Sessions")
            .focus_group()
            .no_focus_follows()
            .growth(rune::GrowthSpec::default())
            .virtual_rows_version(&ends)
            .virtual_rows(
                count,
                ROW,
                |_: &State, index| format!("switch-session-{index}").into(),
                move |s: &State, index| {
                    let group = ends.partition_point(|end| *end <= index);
                    let start = group.checked_sub(1).map_or(0, |i| ends[i]);
                    entry(&s.home, group, index - start)
                },
            );
        menu = menu.child(list);
    }
    overlay_menu(menu, width, height)
}

pub(super) fn overlay_menu(menu: El, width: f32, height: f32) -> El {
    el().key("home-popup")
        .absolute(0., crate::ui::BAR_HEIGHT)
        .size(width, height)
        .child(el().w_full().h_full().fill(overlay(0x0000_0022)).on_press(
            |s: &mut State, tx: &mut rune::Tx| {
                if matches!(s.home.menu, super::Menu::GroupRail { .. }) {
                    s.home.dismiss_removal(tx);
                } else if matches!(s.home.menu, super::Menu::Archive | super::Menu::Rail { .. }) {
                    s.home.dismiss_archive(tx);
                } else if s.home.menu == super::Menu::Transfer {
                    s.home.dismiss_transfer();
                } else {
                    s.home.menu = super::Menu::Closed;
                    s.home.search = None;
                }
            },
        ))
        .child(menu)
}
