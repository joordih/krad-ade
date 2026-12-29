use super::{accent_bg, avatar, caption, mood, scroll, Model, PLUS_ICON};
use crate::{
    runtime::profile::KraddieRecord,
    ui::widgets::{
        box_el, button, c, dot, index, medium, panel, space, BAD, FG, GOOD, INSET, MUTED, SELECTED,
        SUB, WARNING,
    },
    State,
};
use krad_domain::{KraddieMood, KraddieOutcome};
use rune::{col, el, icon, row, El};

fn status_dot_color(record: &KraddieRecord) -> u32 {
    if record.person.switch.is_on() {
        match mood(record) {
            KraddieMood::Idle => 0x3a_3a_3a,
            KraddieMood::Working => 0x3b_5c_f6,
            KraddieMood::Waiting => WARNING,
            KraddieMood::Done => GOOD,
            KraddieMood::Error => BAD,
        }
    } else {
        MUTED
    }
}

pub(super) fn sidebar_status(record: &KraddieRecord) -> String {
    if !record.person.switch.is_on() {
        return "Off".to_owned();
    }
    match mood(record) {
        KraddieMood::Working => record
            .routines
            .iter()
            .find(|r| {
                r.history.latest().is_some_and(|run| {
                    matches!(
                        run.outcome,
                        KraddieOutcome::Starting | KraddieOutcome::Working
                    )
                })
            })
            .map_or_else(
                || "Working".to_owned(),
                |r| format!("Running {}", r.automation.name.as_str()),
            ),
        KraddieMood::Waiting => "Waiting for permission".to_owned(),
        KraddieMood::Error => "Needs attention".to_owned(),
        KraddieMood::Idle | KraddieMood::Done => mood(record).label().to_owned(),
    }
}

pub(super) fn notice_banner(message: &str) -> El {
    row()
        .key("kraddie-notice")
        .h(36.)
        .px(12.)
        .gap(12.)
        .center_y()
        .radius(8.)
        .fill(c(INSET))
        .child(
            caption(message, 13., BAD)
                .help(message.to_owned())
                .grow(1.)
                .min_w(0.)
                .truncate_fade(),
        )
        .child(
            button("Dismiss", false)
                .key("kraddie-notice-dismiss")
                .focusable(true)
                .on_press(|s: &mut State| s.home.kraddies.dismiss_notice()),
        )
}

fn new_kraddie_button() -> El {
    row()
        .key("new-kraddie")
        .label("New Kraddie")
        .role("button")
        .size(28., 28.)
        .center()
        .radius(6.)
        .hover_fill(crate::ui::theme::overlay(0xffff_ff0f))
        .focusable(true)
        .on_press(|s: &mut State, tx: &mut rune::Tx| {
            if s.home.kraddies.creating_kraddie.take().is_none() {
                s.home.kraddies.hatch(tx);
            }
        })
        .child(icon(crate::ui::glyphs::Glyph::Add.or(&PLUS_ICON), 16.).color(c(SUB)))
}

pub(super) fn sidebar(m: &Model, records: &[KraddieRecord], width: f32) -> El {
    let active = m.selected_index(records);
    let mut list = scroll().gap(2.);
    if !records.is_empty() && m.creating_kraddie.is_none() {
        list = list.child(
            el().key("selected-kraddie")
                .absolute(0., 54. * f32::from(index(active)))
                .w_full()
                .h(52.)
                .radius(8.)
                .fill(c(SELECTED))
                .frame_motion(crate::ui::motion::SNAP),
        );
    }
    for (i, record) in records.iter().enumerate() {
        let id = record.person.id();
        let selected = active == i && m.creating_kraddie.is_none();
        let name = record.person.name.as_str();
        let tile = row()
            .h(52.)
            .center_y()
            .gap(10.)
            .px(10.)
            .radius(8.)
            .key(format!("person-{name}"))
            .help(name.to_owned())
            .focusable(true)
            .on_press(move |s: &mut State| {
                s.home.kraddies.selected = Some(id.clone());
                s.home.kraddies.creating_kraddie = None;
                s.home.kraddies.studio = None;
                s.home.kraddies.compass_edit = None;
            })
            .child(
                box_el(32., 8., accent_bg(record))
                    .center()
                    .child(avatar(record, 22.)),
            );
        if width < 100. {
            list = list.child(tile);
            continue;
        }
        let status = sidebar_status(record);
        list = list.child(
            tile.child(
                col()
                    .grow(1.)
                    .min_w(0.)
                    .child(caption(name, 14., if selected { FG } else { SUB }).truncate_fade())
                    .child(caption(&status, 12., MUTED).help(status).truncate_fade()),
            )
            .child(dot(status_dot_color(record))),
        );
    }
    if width < 100. {
        return panel()
            .w(width)
            .padding(8.)
            .child(row().h(36.).center().child(new_kraddie_button()))
            .child(list);
    }
    panel()
        .w(width)
        .padding(8.)
        .child(
            row()
                .h(36.)
                .px(8.)
                .center_y()
                .child(medium("Kraddies"))
                .child(space())
                .child(new_kraddie_button()),
        )
        .child(list)
}
