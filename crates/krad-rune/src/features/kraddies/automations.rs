mod create;
mod detail;
#[cfg(test)]
#[path = "../../../tests/flows/kraddies_automations/suite.rs"]
mod tests;
#[cfg(test)]
use super::TriggerPreset;
use super::{
    accent_bg, avatar_design, caption, relative_stamp, scroll, KraddieRecord, Model,
    NewAutomationForm, MANUAL_ONLY, TRIGGERS_NOT_IN_RUNE,
};
use crate::{
    ui::widgets::{
        box_el, button, c, font, medium, panel, small, space, switch, BAD, FG, GOOD, MUTED,
        SELECTED, SUB, WARNING,
    },
    State,
};
pub(super) use create::new_automation_sheet;
pub(super) use detail::sheet;
use detail::{close, close_button, sheet_frame};
#[cfg(test)]
use krad_domain::KraddieId;
use krad_domain::{
    trigger_label, AutomationKey, KraddieMood, KraddieOutcome, KraddieSchedule, LocalMoment,
    PermissionMode, Weekdays,
};
use krad_store::ShelvedAutomation;
use rune::{col, el, row, Beat, Easing, El, Icon};
use std::{f32::consts::TAU, time::SystemTime};

const CARD_FILL: u32 = 0x1a_1a_1a;
const SHEET_FILL: u32 = 0x1c_1c_1c;
const HIST_OK: u32 = 0x2c_6b_3f;
const HIST_BAD: u32 = 0x7a_1f_23;
const HIST_NONE: u32 = 0x2e_2e_2e;
const HIST_WORKING: u32 = 0x3b_5c_f6;
const HISTORY_SLOTS: usize = 12;
const MINUTES_PER_HOUR: u32 = 60;
const MINUTES_PER_DAY: u32 = 1440;
const SAVED_TRIGGERS: &str = "Saved triggers";

const SPIN: &[Beat] = &[
    Beat::new(0.).rotate(0.),
    Beat::new(0.8).rotate(TAU).easing(Easing::LINEAR),
];

static DAILY_ICON: Icon = Icon::svg(
    "live-daily",
    r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><circle cx="8" cy="8" r="5.5"/><path d="M8 5v3l2 1.5"/></svg>"#,
);
static EVENT_ICON: Icon = Icon::svg(
    "live-event",
    r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><path d="M9 2 4 9h4l-1 5 5-7H8z"/></svg>"#,
);
static CLOSE_ICON: Icon = Icon::svg(
    "live-routine-close",
    r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><path d="m4 4 8 8m0-8-8 8"/></svg>"#,
);
static SPINNER_ICON: Icon = Icon::svg(
    "live-run-spinner",
    r##"<svg viewBox="0 0 16 16" fill="none" stroke-width="1.8"><circle cx="8" cy="8" r="5.5" stroke="#3a3a3a"/><path d="M8 2.5a5.5 5.5 0 0 1 5.5 5.5" stroke="#aeaeae" stroke-linecap="round"/></svg>"##,
);

fn triggers_summary(routine: &ShelvedAutomation) -> String {
    if routine.automation.triggers.is_empty() {
        return "No triggers configured".to_owned();
    }
    routine
        .automation
        .triggers
        .iter()
        .copied()
        .map(trigger_label)
        .collect::<Vec<_>>()
        .join(" · ")
}

fn schedule_cron(schedule: KraddieSchedule) -> String {
    match schedule {
        KraddieSchedule::At { time, days } => {
            let day_spec = match days {
                Weekdays::EVERY_DAY => "*".to_owned(),
                Weekdays::WORKDAYS => "1-5".to_owned(),
                other => other
                    .days()
                    .map(Weekdays::short_name)
                    .collect::<Vec<_>>()
                    .join(","),
            };
            format!("{} {} * * {day_spec}", time.minute(), time.hour())
        }
        KraddieSchedule::Every { minutes } => {
            let count = minutes.get();
            if count < MINUTES_PER_HOUR {
                format!("*/{count} * * * *")
            } else if count % MINUTES_PER_HOUR == 0 && count < MINUTES_PER_DAY {
                format!("0 */{} * * *", count / MINUTES_PER_HOUR)
            } else {
                format!("every {count}m")
            }
        }
    }
}

fn permission_label(mode: Option<PermissionMode>) -> &'static str {
    match mode {
        None => "Default",
        Some(PermissionMode::Manual) => "Ask",
        Some(PermissionMode::AcceptEdits) => "Accept edits",
        Some(PermissionMode::Plan) => "Plan",
        Some(PermissionMode::Auto) => "Auto",
        Some(PermissionMode::DontAsk) => "Don't ask",
        Some(PermissionMode::BypassPermissions) => "Bypass permissions",
    }
}

fn dot_color(outcome: &KraddieOutcome) -> u32 {
    match outcome {
        KraddieOutcome::Finished => GOOD,
        KraddieOutcome::Failed { .. } | KraddieOutcome::Interrupted => BAD,
        KraddieOutcome::NeedsYou => WARNING,
        KraddieOutcome::Starting | KraddieOutcome::Working => HIST_WORKING,
        KraddieOutcome::Refused { .. } => MUTED,
    }
}

fn history_square_color(outcome: &KraddieOutcome) -> u32 {
    match outcome {
        KraddieOutcome::Finished => HIST_OK,
        KraddieOutcome::Failed { .. } | KraddieOutcome::Interrupted => HIST_BAD,
        KraddieOutcome::NeedsYou => WARNING,
        KraddieOutcome::Starting | KraddieOutcome::Working => HIST_WORKING,
        KraddieOutcome::Refused { .. } => HIST_NONE,
    }
}

fn history_bar(routine: &ShelvedAutomation) -> El {
    let mut bar = row().center_y().gap(4.).mt(4.).h(20.);
    let runs = routine
        .history
        .newest_first()
        .take(HISTORY_SLOTS)
        .collect::<Vec<_>>();
    for run in runs.iter().rev() {
        bar = bar.child(box_el(8., 2., history_square_color(&run.outcome)));
    }
    for _ in runs.len()..HISTORY_SLOTS {
        bar = bar.child(box_el(8., 2., HIST_NONE));
    }
    bar
}

fn last_run_label(routine: &ShelvedAutomation, now: LocalMoment) -> String {
    routine.history.latest().map_or_else(
        || "never".to_owned(),
        |run| relative_stamp(run.started, now),
    )
}

fn kraddie_last_summary(routine: &ShelvedAutomation, now: LocalMoment) -> String {
    routine.history.latest().map_or_else(
        || "Never run".to_owned(),
        |run| {
            format!(
                "Ran {} · {}",
                relative_stamp(run.started, now),
                run.outcome.label()
            )
        },
    )
}

pub(super) fn kraddie_routines(record: &KraddieRecord) -> El {
    if record.routines.is_empty() {
        return small("No saved automations");
    }
    let now = LocalMoment::utc(SystemTime::now());
    let id = record.person.id();
    let count = record.routines.len();
    col()
        .w_full()
        .max_w(720.)
        .growth(rune::GrowthSpec::default())
        .virtual_rows_version(count)
        .virtual_rows(
            count,
            65.,
            |_: &State, i| format!("profile-routine-{i}").into(),
            move |s: &State, i| {
                let Some(record) = current_records(s).iter().find(|r| r.person.id() == id) else {
                    return el();
                };
                record.routines.get(i).map_or_else(el, |routine| {
                    routine_row(record, &s.home.kraddies, routine, now)
                })
            },
        )
}

fn current_records(s: &State) -> &[KraddieRecord] {
    s.home
        .kraddies
        .live
        .as_deref()
        .or_else(|| s.home.profile_ready().map(|p| p.kraddies.as_slice()))
        .unwrap_or_default()
}

fn routine_row(
    record: &KraddieRecord,
    m: &Model,
    routine: &ShelvedAutomation,
    now: LocalMoment,
) -> El {
    let a = &routine.automation;
    let key = AutomationKey::new(record.person.id(), a.id);
    let current_switch = m.switch_for(&key, a.switch);
    let enabled = record.person.switch.is_on() && current_switch.is_on();
    let open_key = key.clone();
    let toggle_key = key.clone();
    let entry = row()
        .key(format!("kraddie-routine-{}", key.automation))
        .h(64.)
        .center_y()
        .gap(14.)
        .focusable(true)
        .role("button")
        .label(a.name.as_str().to_owned())
        .on_press(move |s: &mut State| s.home.kraddies.open_sheet(open_key.clone()))
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .child(caption(a.name.as_str(), 14., FG).truncate_fade())
                .child(caption(triggers_summary(routine), 13., MUTED).truncate_fade()),
        )
        .child(caption(kraddie_last_summary(routine, now), 13., SUB))
        .child(
            switch(enabled, false)
                .key(format!("kraddie-switch-{}", key.automation))
                .role("switch")
                .checked(enabled)
                .label(SAVED_TRIGGERS)
                .help(TRIGGERS_NOT_IN_RUNE)
                .focusable(true)
                .on_press(move |s: &mut State| {
                    s.home
                        .kraddies
                        .toggle_automation(toggle_key.clone(), current_switch);
                }),
        );
    col()
        .w_full()
        .child(entry)
        .child(el().h(1.).fill(crate::ui::theme::overlay(0xffff_ff0f)))
}

fn card(m: &Model, owner: &KraddieRecord, routine: &ShelvedAutomation, now: LocalMoment) -> El {
    let a = &routine.automation;
    let key = AutomationKey::new(owner.person.id(), a.id);
    let current_switch = m.switch_for(&key, a.switch);
    let enabled = owner.person.switch.is_on() && current_switch.is_on();
    let selected = m.sheet.as_ref() == Some(&key);
    let open_key = key.clone();
    let toggle_key = key.clone();
    let last = last_run_label(routine, now);
    col()
        .key(format!("{}-{}", key.kraddie, key.automation))
        .w(0.)
        .grow(1.)
        .min_w(0.)
        .gap(6.)
        .padding(14.)
        .radius(10.)
        .fill(c(if selected { SELECTED } else { CARD_FILL }))
        .opacity(if enabled { 1. } else { 0.55 })
        .role("button")
        .label(a.name.as_str().to_owned())
        .focusable(true)
        .on_press(move |s: &mut State| s.home.kraddies.open_sheet(open_key.clone()))
        .child(
            row()
                .gap(10.)
                .center_y()
                .child(
                    box_el(22., 6., accent_bg(owner))
                        .center()
                        .child(avatar_design(
                            &owner.person.design,
                            KraddieMood::of_run(
                                None,
                                routine.history.latest().map(|run| &run.outcome),
                            ),
                            16.,
                        )),
                )
                .child(
                    caption(a.name.as_str(), 14., FG)
                        .font(font(14., 500.))
                        .grow(1.)
                        .min_w(0.)
                        .truncate_fade(),
                )
                .child(
                    switch(enabled, true)
                        .key(format!("auto-switch-{}-{}", key.kraddie, key.automation))
                        .role("switch")
                        .checked(enabled)
                        .label(SAVED_TRIGGERS)
                        .help(TRIGGERS_NOT_IN_RUNE)
                        .focusable(true)
                        .on_press(move |s: &mut State| {
                            s.home
                                .kraddies
                                .toggle_automation(toggle_key.clone(), current_switch);
                        }),
                ),
        )
        .child(caption(triggers_summary(routine), 13., SUB).truncate_fade())
        .child(
            history_bar(routine)
                .child(space())
                .child(caption(last, 12., MUTED)),
        )
}

mod grid;

pub(super) fn automations(m: &Model, records: &[KraddieRecord], width: f32) -> El {
    let columns = if width >= 1060. {
        3
    } else if width >= 720. {
        2
    } else {
        1
    };
    let count = records.iter().map(|r| r.routines.len()).sum::<usize>();
    let owners = records.iter().filter(|r| !r.routines.is_empty()).count();
    let summary = format!(
        "{count} {} across {owners} {}",
        if count == 1 { "routine" } else { "routines" },
        if owners == 1 { "Kraddie" } else { "Kraddies" }
    );
    let mut header = row()
        .h(56.)
        .px(20.)
        .gap(12.)
        .center_y()
        .child(medium("Automations"))
        .child(caption(summary, 13., MUTED))
        .child(space());
    if let Some(record) = records.get(m.selected_index(records)) {
        let id = record.person.id();
        header = header.child(
            button("New automation", true)
                .key("new-automation")
                .focusable(true)
                .on_press(move |s: &mut State| {
                    s.home.kraddies.sheet = None;
                    s.home.kraddies.creating_automation = Some(NewAutomationForm::new(id.clone()));
                }),
        );
    }
    panel()
        .grow(1.)
        .clip_rounded(crate::ui::island::PANEL_RADIUS)
        .child(header)
        .child(
            scroll()
                .mt(4.)
                .px(20.)
                .pb(20.)
                .gap(12.)
                .child(
                    caption(
                        format!("{MANUAL_ONLY} · {TRIGGERS_NOT_IN_RUNE}"),
                        13.,
                        MUTED,
                    )
                    .key("automations-manual-note")
                    .wrap()
                    .w_full(),
                )
                .child(grid::view(records, columns)),
        )
}
