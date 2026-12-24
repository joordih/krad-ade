use super::{
    super::{
        caption, mono_text, relative_stamp, scroll, KraddieRecord, Model, TRIGGERS_NOT_IN_RUNE,
    },
    dot_color, permission_label, schedule_cron, CLOSE_ICON, DAILY_ICON, EVENT_ICON, SAVED_TRIGGERS,
    SHEET_FILL, SPIN, SPINNER_ICON,
};
use crate::{
    ui::widgets::{button, c, dot, font, label, line, small, space, BODY, FG, INSET, MUTED, SUB},
    State,
};
use krad_domain::{
    model_label, run_stamp, trigger_label, AutomationKey, KraddieOutcome, LocalMoment, Trigger,
    MANUAL_LABEL,
};
use krad_store::ShelvedAutomation;
use rune::{col, el, icon, row, Color, El, Sequence, Shadow, Transition};
use std::time::SystemTime;

pub(super) fn close(s: &mut State) {
    s.home.kraddies.close();
}

fn triggers_section(routine: &ShelvedAutomation) -> El {
    let mut section = col()
        .gap(6.)
        .child(small(SAVED_TRIGGERS))
        .child(caption(TRIGGERS_NOT_IN_RUNE, 13., MUTED).key("saved-triggers-note"));
    if routine.automation.triggers.is_empty() {
        return section.child(
            row()
                .h(38.)
                .px(11.)
                .gap(10.)
                .center_y()
                .radius(6.)
                .border(1., crate::ui::theme::wash().alpha(0.1))
                .child(
                    icon(crate::ui::glyphs::Glyph::Automation.or(&EVENT_ICON), 14.).color(c(MUTED)),
                )
                .child(label("No triggers configured", 14., MUTED)),
        );
    }
    for (i, trigger) in routine.automation.triggers.iter().copied().enumerate() {
        let mut box_row = row()
            .key(format!("trigger-{i}"))
            .h(38.)
            .px(11.)
            .gap(10.)
            .center_y()
            .radius(6.)
            .border(1., crate::ui::theme::wash().alpha(0.1));
        match trigger {
            Trigger::Schedule { schedule } => {
                box_row = box_row
                    .child(
                        icon(crate::ui::glyphs::Glyph::Clock.or(&DAILY_ICON), 14.).color(c(MUTED)),
                    )
                    .child(
                        caption(trigger_label(trigger), 14., FG)
                            .grow(1.)
                            .min_w(0.)
                            .truncate_fade(),
                    )
                    .child(mono_text(schedule_cron(schedule), 12., MUTED));
            }
            Trigger::Manual => {
                box_row = box_row
                    .child(
                        icon(crate::ui::glyphs::Glyph::Automation.or(&EVENT_ICON), 14.)
                            .color(c(MUTED)),
                    )
                    .child(caption(MANUAL_LABEL, 14., FG).truncate_fade());
            }
            Trigger::App { .. } | Trigger::CodeHost { .. } => {
                box_row = box_row
                    .child(
                        icon(crate::ui::glyphs::Glyph::Automation.or(&EVENT_ICON), 14.)
                            .color(c(MUTED)),
                    )
                    .child(
                        caption(trigger_label(trigger), 14., FG)
                            .grow(1.)
                            .min_w(0.)
                            .truncate_fade(),
                    );
            }
        }
        section = section.child(box_row);
    }
    section
}

fn metadata_section(owner: &KraddieRecord, routine: &ShelvedAutomation) -> El {
    let a = &routine.automation;
    let mut harness = a
        .harness
        .unwrap_or(owner.person.harness)
        .display_name()
        .to_owned();
    if let Some(model) = a.model.as_ref().or(owner.person.model.as_ref()) {
        harness.push_str(" · ");
        harness.push_str(&model_label(model.as_str()));
    }
    let permissions = permission_label(a.permission_mode.or(owner.person.settings.permissions));
    let works_in = a.session.working_copy.label();
    let mut info = row().gap(24.);
    for (title, value) in [
        ("Harness", harness),
        ("Permission mode", permissions.to_owned()),
        ("Works in", works_in.to_owned()),
    ] {
        info = info.child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(4.)
                .child(small(title))
                .child(caption(value, 13., FG).truncate_fade()),
        );
    }
    info
}

fn spinner() -> El {
    el().key("run-spinner")
        .size(12., 12.)
        .child(icon(&SPINNER_ICON, 12.))
        .sequence(Sequence::new(SPIN).repeating())
}

fn run_row(indicator: El, title: String, stamp: String, help: Option<String>) -> El {
    let mut stamp_el = mono_text(stamp, 12., MUTED);
    if let Some(tooltip) = help {
        stamp_el = stamp_el.help(tooltip);
    }
    row()
        .h(34.)
        .pt(1.)
        .center_y()
        .gap(10.)
        .child(
            el().absolute(0., 0.)
                .h(1.)
                .w_full()
                .fill(crate::ui::theme::wash().alpha(0.04)),
        )
        .child(indicator)
        .child(caption(title, 13., BODY).grow(1.).min_w(0.).truncate_fade())
        .child(stamp_el)
}

fn run_history_section(
    m: &Model,
    owner: &KraddieRecord,
    routine: &ShelvedAutomation,
    now: LocalMoment,
) -> El {
    let key = AutomationKey::new(owner.person.id(), routine.automation.id);
    let run_key = key.clone();
    let is_running = m.running.contains(&key);
    let mut section = col().gap(2.).child(
        row()
            .center_y()
            .mb(4.)
            .child(small("Runs"))
            .child(space())
            .child(
                button("Run now", false)
                    .px(11.)
                    .h(28.)
                    .key("live-run-now")
                    .focusable(true)
                    .on_press(move |s: &mut State| {
                        s.home.kraddies.run_automation(run_key.clone());
                    }),
            ),
    );
    if is_running {
        section = section.child(
            run_row(
                spinner(),
                "Running · manual".to_owned(),
                "now".to_owned(),
                None,
            )
            .key("live-running-row"),
        );
    }
    if routine.history.is_empty() && !is_running {
        return section.child(small("No runs recorded"));
    }
    for (i, run) in routine.history.newest_first().enumerate() {
        let active = matches!(
            run.outcome,
            KraddieOutcome::Starting | KraddieOutcome::Working
        );
        let indicator = if active {
            spinner()
        } else {
            dot(dot_color(&run.outcome))
        };
        section = section.child(
            run_row(
                indicator,
                format!("{} · {}", run.wake.label(), run.outcome.label()),
                relative_stamp(run.started, now),
                Some(format!("{} UTC", run_stamp(run.started, now.offset))),
            )
            .key(format!("run-row-{i}")),
        );
    }
    section
}

pub(super) fn sheet_frame(key: &'static str, width: f32, header: El, body: El) -> El {
    row()
        .absolute(0., 0.)
        .w_full()
        .h_full()
        .padding(8.)
        .child(
            el().absolute(0., 0.)
                .w_full()
                .h_full()
                .fill(Color::BLACK.alpha(103. / 255.))
                .radius(10.)
                .key("live-routine-scrim")
                .transition(Transition::opacity())
                .transition_motion(crate::ui::motion::SETTLE, crate::ui::motion::SETTLE_EXIT)
                .label("Close sheet")
                .on_press(close),
        )
        .child(space())
        .child(
            col()
                .key(key)
                .w((width - 16.).min(522.))
                .h_full()
                .padding(1.)
                .radius(10.)
                .fill(c(SHEET_FILL))
                .border(1., crate::ui::theme::wash().alpha(0.1))
                .box_shadow(Shadow {
                    x: 0.,
                    y: 16.,
                    blur: 48.,
                    spread: -6.,
                    color: Color::BLACK.alpha(0.6),
                    inset: false,
                })
                .transition(Transition::offset(560., 0.))
                .transition_motion(crate::ui::motion::GLIDE, crate::ui::motion::GLIDE_EXIT)
                .child(header)
                .child(line())
                .child(body),
        )
}

pub(super) fn close_button() -> El {
    row()
        .key("Close automation")
        .size(32., 32.)
        .center()
        .radius(6.)
        .hover_fill(crate::ui::theme::wash().alpha(0.06))
        .label("Close")
        .role("button")
        .focusable(true)
        .on_press(close)
        .child(icon(crate::ui::glyphs::Glyph::Close.or(&CLOSE_ICON), 16.).color(c(SUB)))
}

pub(in crate::features::kraddies) fn sheet(
    m: &Model,
    owner: &KraddieRecord,
    routine: &ShelvedAutomation,
    width: f32,
) -> El {
    let a = &routine.automation;
    let now = LocalMoment::utc(SystemTime::now());
    let header = row()
        .h(56.)
        .pl(20.)
        .pr(12.)
        .gap(10.)
        .center_y()
        .child(
            caption(a.name.as_str(), 14., FG)
                .font(font(14., 500.))
                .truncate_fade(),
        )
        .child(caption(owner.person.name.as_str(), 13., MUTED).truncate_fade())
        .child(space())
        .child(close_button());
    let instructions = col().gap(6.).child(small("Instructions")).child(
        col()
            .min_h(96.)
            .radius(6.)
            .px(13.)
            .py(11.)
            .fill(c(INSET))
            .border(1., crate::ui::theme::wash().alpha(0.08))
            .child(
                caption(
                    if a.instructions.is_empty() {
                        "No instructions"
                    } else {
                        a.instructions.as_str()
                    },
                    14.,
                    if a.instructions.is_empty() {
                        MUTED
                    } else {
                        BODY
                    },
                )
                .wrap()
                .w_full()
                .selectable(true),
            ),
    );
    let body = scroll()
        .padding(20.)
        .gap(18.)
        .child(triggers_section(routine))
        .child(instructions)
        .child(metadata_section(owner, routine))
        .child(run_history_section(m, owner, routine, now));
    sheet_frame("live-routine-sheet", width, header, body)
}
