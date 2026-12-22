use super::{
    format::{badge_letter, plural},
    state::{Intent, Model, Notice},
    DISABLED_OPACITY, UNDO_INK,
};
use crate::{
    runtime::profile::Environment,
    ui::widgets::{c, dot, font, hair, label, strip, ACTIVE, DARK, GOLD, GREEN, RED, WHITE},
    State,
};
use krad_domain::{VariantId, VariantRun, VariantRuns, VariantStatus, WinnerOutcome};
use rune::{row, El};

const TOAST_BORDER: u32 = 0x3a_3a3a;
const CONFIRM_FILL: u32 = 0xed_e8_e4;
const TOAST_HEIGHT: f32 = 42.;
const TOAST_BOTTOM: f32 = 24.;
const TOAST_MAX_WIDTH: f32 = 520.;
const TOAST_MIN_WIDTH: f32 = 280.;
const TOAST_GUTTER: f32 = 8.;

fn letter_of(run: &VariantRun, variant: VariantId) -> Option<String> {
    run.variants
        .iter()
        .position(|v| v.id == variant)
        .map(badge_letter)
}

fn text_button(key: &str, title: &str) -> El {
    row()
        .key(key)
        .label(title)
        .role("button")
        .focusable(true)
        .px(8.)
        .h(26.)
        .radius(6.)
        .center()
        .hover(hair())
        .child(label(title, 13., UNDO_INK))
}

fn dismiss() -> El {
    text_button("dismiss-notice", "Dismiss").on_press(|s: &mut State| {
        s.home.variants.notice = None;
    })
}

fn frame(key: &str, ink: u32, message: &str, buttons: Vec<El>, width: f32) -> El {
    let toast_width = TOAST_MAX_WIDTH.min((width - 2. * TOAST_GUTTER).max(TOAST_MIN_WIDTH));
    let mut toast = strip(10.)
        .key(key)
        .pin(
            Some(((width - toast_width) * 0.5).max(TOAST_GUTTER)),
            None,
            None,
            Some(TOAST_BOTTOM),
        )
        .frame_motion(crate::ui::motion::SETTLE)
        .size(toast_width, TOAST_HEIGHT)
        .pl(15.)
        .pr(9.)
        .radius(8.)
        .border(1., c(TOAST_BORDER))
        .fill(c(ACTIVE))
        .shadow(16., 48., c(0).alpha(0.6))
        .child(dot(ink))
        .child(
            label(message, 13., WHITE)
                .grow(1.)
                .min_w(0.)
                .truncate_fade()
                .help_when_truncated(message),
        );
    for button in buttons {
        toast = toast.child(button);
    }
    toast
}

fn staged_toast(
    model: &Model,
    env: &Environment,
    run: &VariantRun,
    staged: VariantId,
    width: f32,
) -> Option<El> {
    let letter = letter_of(run, staged)?;
    let message = format!("Apply variant {letter}? Attempts stay available until cleanup.");
    let confirm = row()
        .key("confirm-pick")
        .label("Confirm & apply")
        .role("button")
        .px(10.)
        .h(26.)
        .radius(6.)
        .center()
        .fill(c(CONFIRM_FILL))
        .child(label("Confirm & apply", 12.5, DARK).font(font(12.5, 500.)));
    let confirm = if model.can_act(&env.id) {
        let environment = env.id.clone();
        let run_id = run.id;
        confirm.focusable(true).on_press(move |s: &mut State| {
            s.home.variants.pick(&environment, run_id, staged);
        })
    } else {
        confirm.opacity(DISABLED_OPACITY)
    };
    let cancel = text_button("cancel-pick", "Cancel").on_press(|s: &mut State| {
        s.home.variants.reset();
    });
    Some(frame(
        "toast",
        GREEN,
        &message,
        vec![confirm, cancel],
        width,
    ))
}

fn picked_toast(run: &VariantRun, width: f32) -> Option<El> {
    let decision = run.decision?;
    let letter = letter_of(run, decision.winner)?;
    let discarded = run
        .variants
        .iter()
        .filter(|v| matches!(v.status, VariantStatus::Discarded))
        .count();
    let outcome = match decision.outcome {
        WinnerOutcome::ApplyOntoBase => "merged into group",
        WinnerOutcome::KeepWorktree => "kept as session",
    };
    let message = format!(
        "Variant {letter} {outcome}. {} discarded.",
        plural(discarded, "attempt", "attempts")
    );
    Some(frame(
        "toast-picked",
        GREEN,
        &message,
        vec![dismiss()],
        width,
    ))
}

pub(super) fn busy_text(model: &Model, env: &Environment, runs: &VariantRuns) -> Option<String> {
    match model.busy_on(&env.id)? {
        Intent::Undo(_) => Some("Restoring the base and attempts…".into()),
        Intent::Finalize(_) => Some("Closing retained attempts…".into()),
        Intent::Start => Some("Starting variant run…".to_owned()),
        Intent::Pick { run, winner } => {
            let letter = runs.run(*run).and_then(|found| letter_of(found, *winner))?;
            Some(format!("Merging variant {letter} into the group…"))
        }
        Intent::Retest { run, variant, .. } => {
            let letter = runs
                .run(*run)
                .and_then(|found| letter_of(found, *variant))?;
            Some(format!("Retesting variant {letter}…"))
        }
    }
}

pub(super) fn toast(
    model: &Model,
    env: &Environment,
    runs: &VariantRuns,
    shown: Option<(&VariantRun, Option<VariantId>)>,
    width: f32,
) -> Option<El> {
    if let Some(text) = busy_text(model, env, runs) {
        return Some(frame("toast-busy", GOLD, &text, Vec::new(), width));
    }
    if let Some((run, _)) = shown.filter(|(r, _)| r.recovery.is_some()) {
        if let Some(Notice::Failed(message)) = &model.notice {
            return Some(frame("toast-failed", RED, message, vec![dismiss()], width));
        }
        return recovery(model, env, run, width);
    }
    match &model.notice {
        Some(Notice::Failed(message)) => {
            return Some(frame("toast-failed", RED, message, vec![dismiss()], width));
        }
        Some(Notice::Picked { environment, run })
            if environment == &env.id && shown.is_some_and(|(r, _)| r.id == *run) =>
        {
            if let Some(toast) = runs.run(*run).and_then(|found| picked_toast(found, width)) {
                return Some(toast);
            }
        }
        _ => {}
    }
    let (run, staged) = shown?;
    staged_toast(model, env, run, staged?, width)
}

fn recovery(model: &Model, env: &Environment, run: &VariantRun, width: f32) -> Option<El> {
    let winner = run.decision?.winner;
    let letter = letter_of(run, winner)?;
    let id = run.id;
    let environment = env.id.clone();
    if !model.can_act(&environment) {
        return None;
    }
    if matches!(&model.notice,Some(Notice::Finalize(name,r)) if *name==environment && *r==id) {
        let confirm = text_button("confirm-cleanup", "Close attempts")
            .on_press(move |s: &mut State| s.home.variants.recover(&environment, id, winner, true));
        let cancel = text_button("cancel-cleanup", "Cancel")
            .on_press(|s: &mut State| s.home.variants.notice = None);
        return Some(frame(
            "toast-cleanup",
            GOLD,
            "Close all attempts and give up Undo?",
            vec![cancel, confirm],
            width,
        ));
    }
    let workspace = environment.clone();
    let undo = text_button("undo", "Undo")
        .on_press(move |s: &mut State| s.home.variants.recover(&workspace, id, winner, false));
    let finish = text_button("cleanup", "Clean up…").on_press(move |s: &mut State| {
        s.home.variants.notice = Some(Notice::Finalize(environment.clone(), id));
    });
    Some(frame(
        "toast-picked",
        GREEN,
        &format!("Variant {letter} applied. Attempts retained."),
        vec![undo, finish],
        width,
    ))
}
