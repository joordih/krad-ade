use crate::{
    features::chat::{assistant_text, Model, Place, WorkerKind},
    ui::tokens::{button, ink, label, CARD, DIM, FG, SOFT},
    ui::{markdown::Arrival, theme::wash},
    State,
};
use krad_domain::{WorkerOutcome, WorkerReport};
use rune::{col, row, spacer, El};

const HARNESS_SEPARATOR: &str = " · ";
const PREVIEW_CHARS: usize = 220;

const fn kind(outcome: WorkerOutcome) -> WorkerKind {
    match outcome {
        WorkerOutcome::Finished | WorkerOutcome::Stopped | WorkerOutcome::Closed => {
            WorkerKind::Done
        }
        WorkerOutcome::Failed => WorkerKind::Error,
    }
}

fn preview(reply: &str) -> String {
    let line = reply
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    line.chars().take(PREVIEW_CHARS).collect()
}

pub(crate) fn toggle_key(index: usize, position: usize) -> (usize, usize) {
    (index, usize::MAX - 1 - position)
}

fn card(model: &Model, report: &WorkerReport, key: (usize, usize)) -> El {
    let worker = report.worker;
    let ran_on = report.ran_on.clone();
    let seat = model.seat;
    let is_expanded = model.is_output_expanded(key);
    let harness = report
        .ran_on
        .split_once(HARNESS_SEPARATOR)
        .map_or(report.ran_on.as_str(), |(harness, _)| harness);
    let head = row()
        .gap(8.)
        .center_y()
        .w_full()
        .child(super::logo(harness, kind(report.outcome)))
        .child(
            col()
                .grow(1.)
                .w(0.)
                .min_w(0.)
                .child(label(&report.name, 14., FG).truncate_fade())
                .child(
                    label(
                        format!("Subagent {} · {}", report.outcome.label(), report.ran_on),
                        12.,
                        DIM,
                    )
                    .truncate_fade(),
                ),
        )
        .child(
            button("Open")
                .key(format!("report-open-{}-{}", key.0, worker.0))
                .label(format!("Open {}", report.name))
                .press_on_return()
                .h(28.)
                .px(10.)
                .child(label("Open", 13., SOFT))
                .on_press(move |s: &mut State| {
                    s.home.open_reported(worker, &ran_on);
                }),
        );
    let mut card = col()
        .key(format!("worker-report-{}-{}", key.0, worker.0))
        .w_full()
        .padding(12.)
        .gap(8.)
        .radius(10.)
        .fill(ink(CARD))
        .border(1., wash().alpha(0.08))
        .child(head);
    if report.reply.is_empty() {
        return card;
    }
    card = card.child(if is_expanded {
        assistant_text(model, &report.reply, Place::main(key), Arrival::Settled)
    } else {
        label(preview(&report.reply), 13., SOFT).truncate_fade()
    });
    if !is_expanded && preview(&report.reply) == report.reply {
        return card;
    }
    let title = if is_expanded {
        "Hide answer"
    } else {
        "Show answer"
    };
    card.child(
        row()
            .child(
                button(title)
                    .key(format!("report-toggle-{}-{}", key.0, worker.0))
                    .press_on_return()
                    .h(26.)
                    .px(8.)
                    .child(label(title, 12., DIM))
                    .on_press(move |s: &mut State| seat.chat_mut(s).toggle_output(key)),
            )
            .child(spacer()),
    )
}

pub(crate) fn cards(model: &Model, text: &str, index: usize) -> Option<El> {
    let reports = WorkerReport::parse(text);
    if reports.is_empty() {
        return None;
    }
    let mut list = col().w_full().gap(8.);
    for (position, report) in reports.iter().enumerate() {
        list = list.child(card(model, report, toggle_key(index, position)));
    }
    Some(list)
}
