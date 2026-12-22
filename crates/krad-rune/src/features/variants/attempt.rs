use super::{
    format::{badge_letter, format_elapsed, format_tokens},
    state::{can_win, changes_of, Intent, Model},
    DISABLED_OPACITY,
};
use crate::{
    ui::widgets::{
        c, compact_body, heading, label, mono, sized_button as button, space, strip, BODY, CARD,
        DARK, GOLD, GREEN, MARK, MUTED, RED, SUB, WHITE,
    },
    State,
};
use krad_domain::{TestVerdict, Variant, VariantId, VariantRun, VariantStatus, WinnerOutcome};
use rune::{col, row, Curve, Easing, El, ScrollSpec};
use std::time::SystemTime;

pub(super) const DIVIDER: u32 = 0x23_2323;
const LOG_BORDER: u32 = 0x1f_1f1f;
pub(super) const MIN_COLUMN_WIDTH: f32 = 300.;
const MAX_INLINE_FILES: usize = 5;
const FADE_IN_SECS: f32 = 0.14;
const FADE_OUT_SECS: f32 = 0.09;
const WINNER_SHARE: f32 = 0.5;
const NO_VALUE: &str = "—";

pub(super) struct Context<'a> {
    pub(super) model: &'a Model,
    pub(super) environment: &'a str,
    pub(super) run: &'a VariantRun,
    pub(super) active_winner: Option<VariantId>,
    pub(super) staged: Option<VariantId>,
    pub(super) available: f32,
    pub(super) compact: bool,
}

fn test_verdict(v: &Variant) -> Option<TestVerdict> {
    v.test.as_ref().map(|test| test.verdict).or(match v.status {
        VariantStatus::Tested { verdict } => Some(verdict),
        _ => None,
    })
}

fn verdict(v: &Variant) -> (&'static str, u32) {
    match test_verdict(v) {
        Some(TestVerdict::Passed) => ("Passed", GREEN),
        Some(TestVerdict::Failed) => ("Failed", RED),
        Some(TestVerdict::CouldNotRun) => ("Not run", GOLD),
        None if matches!(v.status, VariantStatus::Testing) => ("Running", GOLD),
        None => (NO_VALUE, MUTED),
    }
}

fn checks(v: &Variant) -> (&'static str, u32) {
    match test_verdict(v) {
        Some(TestVerdict::Passed) => ("pass", GREEN),
        Some(TestVerdict::Failed) => ("fail", RED),
        _ if matches!(v.status, VariantStatus::Failed { .. }) => ("fail", RED),
        _ => (NO_VALUE, MUTED),
    }
}

fn metrics(v: &Variant) -> El {
    let (tests, tests_ink) = verdict(v);
    let (checks_text, checks_ink) = checks(v);
    let diff = v.diff.as_ref().map_or_else(
        || NO_VALUE.to_owned(),
        |d| format!("+{} −{}", d.added, d.removed),
    );
    let cost = if v.spent.cost.is_zero() {
        NO_VALUE.to_owned()
    } else {
        v.spent.cost.to_string()
    };
    let tokens = if v.spent.tokens.is_empty() {
        NO_VALUE.to_owned()
    } else {
        format_tokens(v.spent.tokens.total())
    };
    let time = v
        .finished_at
        .and_then(|end| v.elapsed(end))
        .or_else(|| v.elapsed(SystemTime::now()))
        .map_or_else(|| NO_VALUE.to_owned(), format_elapsed);
    let mut table = col().gap(1.).fill(c(DIVIDER)).radius(8.).clip_rounded(8.);
    for group in [
        [
            ("Tests", tests, tests_ink),
            ("Diff", &diff, BODY),
            ("Cost", &cost, BODY),
        ],
        [
            ("Tokens", &tokens, BODY),
            ("Time", &time, BODY),
            ("Checks", checks_text, checks_ink),
        ],
    ] {
        let mut line = row().gap(1.);
        for (name, value, color) in group {
            line = line.child(
                col()
                    .w(0.)
                    .grow(1.)
                    .min_w(0.)
                    .px(12.)
                    .py(10.)
                    .fill(c(CARD))
                    .child(label(name, 12., MUTED))
                    .child(
                        mono(value, 14., color)
                            .truncate_fade()
                            .help_when_truncated(value),
                    ),
            );
        }
        table = table.child(line);
    }
    table
}

fn files_list(ctx: &Context<'_>, v: &Variant, badge: &str, interactive: bool) -> Option<El> {
    let diff = v.diff.as_ref()?;
    let mut files = col().gap(2.);
    for (i, file) in diff.files.iter().take(MAX_INLINE_FILES).enumerate() {
        let path = file.path.display().to_string();
        let row = strip(8.)
            .h(26.)
            .child(
                mono(&path, 12.5, SUB)
                    .grow(1.)
                    .min_w(0.)
                    .truncate_fade()
                    .help_when_truncated(path),
            )
            .child(mono(&format!("+{}", file.added), 12., GREEN))
            .child(mono(&format!("−{}", file.removed), 12., RED));
        let row = if interactive {
            if let Some(target) = changes_of(ctx.environment, ctx.run, v) {
                let selection = super::diff::Selection::new(ctx.run, v, Some(file.path.clone()));
                row.key(format!("variant-file-{badge}-{i}"))
                    .role("button")
                    .label(format!("Open diff for {}", file.path.display()))
                    .focusable(true)
                    .hover(super::hair())
                    .on_press(move |s: &mut State| {
                        s.home
                            .variants
                            .request_diff(target.clone(), selection.clone());
                    })
            } else {
                row
            }
        } else {
            row
        };
        files = files.child(row);
    }
    let hidden = diff.files.len().saturating_sub(MAX_INLINE_FILES) + diff.more_files;
    if hidden > 0 {
        let suffix = if hidden == 1 { "file" } else { "files" };
        files = files.child(label(&format!("+{hidden} additional {suffix}"), 12., MUTED));
    }
    Some(files)
}

fn summary(run: &VariantRun, v: &Variant) -> El {
    let mut log = col()
        .grow(1.)
        .min_h(0.)
        .gap(8.)
        .radius(8.)
        .border(1., c(LOG_BORDER))
        .padding(12.)
        .fill(c(DARK))
        .scroll(ScrollSpec::default());
    log = log.child(compact_body(v.status.label(), BODY).wrap().w_full());
    if let VariantStatus::Failed { reason } = &v.status {
        log = log.child(label(reason, 13., RED).wrap_anywhere().w_full());
    }
    if let Some(tree) = &v.worktree {
        log = log
            .child(mono(&tree.branch, 12., SUB).wrap_anywhere().w_full())
            .child(
                mono(&tree.path.display().to_string(), 12., MUTED)
                    .wrap_anywhere()
                    .w_full(),
            );
    }
    if let Some(task) = &run.test {
        log = log.child(label(&task.name, 13., BODY).wrap().w_full());
    }
    if let Some(test) = &v.test {
        let at = format!("{} · {:.1}s", test.verdict.label(), test.took.as_secs_f64());
        log = log
            .child(label(&at, 13., verdict(v).1))
            .child(mono(&test.tail, 12., MUTED).wrap_anywhere().w_full());
    }
    log
}

fn inert(el: El, reason: &str) -> El {
    el.opacity(DISABLED_OPACITY).help(reason.to_owned())
}

fn decided_label(outcome: WinnerOutcome) -> &'static str {
    match outcome {
        WinnerOutcome::ApplyOntoBase => "Merged into group",
        WinnerOutcome::KeepWorktree => "Kept as session",
    }
}

fn keep_button(ctx: &Context<'_>, v: &Variant, badge: &str, interactive: bool) -> Option<El> {
    if let Some(decision) = ctx.run.decision {
        return (decision.winner == v.id)
            .then(|| button(decided_label(decision.outcome), 32., 12., true));
    }
    let picking = matches!(
        ctx.model.busy_on(ctx.environment),
        Some(Intent::Pick { run, winner }) if *run == ctx.run.id && *winner == v.id
    );
    if picking {
        return Some(button("Merging…", 32., 12., true).key(format!("keep-{badge}")));
    }
    let staged = ctx.staged == Some(v.id);
    let title = if staged {
        "Merge into group"
    } else {
        "Keep this one"
    };
    let keep = button(title, 32., 12., true).key(format!("keep-{badge}"));
    if !can_win(v) {
        return Some(inert(keep, v.status.label()));
    }
    if let Some(reason) = ctx.model.blocked(ctx.environment) {
        return Some(inert(keep, reason));
    }
    if !interactive || ctx.model.busy.is_some() {
        return Some(keep.opacity(DISABLED_OPACITY));
    }
    let environment = ctx.environment.to_owned();
    let (run, variant) = (ctx.run.id, v.id);
    Some(keep.focusable(true).on_press(move |s: &mut State| {
        let model = &mut s.home.variants;
        if model.staged == Some(variant) {
            model.pick(&environment, run, variant);
        } else {
            model.stage(environment.clone(), run, variant);
        }
    }))
}

fn diff_button(ctx: &Context<'_>, v: &Variant, badge: &str, interactive: bool) -> El {
    let open = button("Open diff", 32., 12., false).key(format!("diff-{badge}"));
    let Some(target) = changes_of(ctx.environment, ctx.run, v) else {
        return inert(open, "Its worktree was discarded");
    };
    if !interactive {
        return open;
    }
    let selection = super::diff::Selection::new(ctx.run, v, None);
    open.focusable(true).on_press(move |s: &mut State| {
        s.home
            .variants
            .request_diff(target.clone(), selection.clone());
    })
}

fn retest_button(ctx: &Context<'_>, v: &Variant, badge: &str, interactive: bool) -> Option<El> {
    let offered = ctx.run.decision.is_none()
        && ctx.run.test.is_some()
        && v.worktree.is_some()
        && v.status.is_settled()
        && !v.status.is_closed();
    if !offered {
        return None;
    }
    let retesting = matches!(
        ctx.model.busy_on(ctx.environment),
        Some(Intent::Retest { run, variant, .. }) if *run == ctx.run.id && *variant == v.id
    );
    let title = if retesting { "Retesting…" } else { "Retest" };
    let retest = button(title, 32., 12., false).key(format!("retest-{badge}"));
    if let Some(reason) = ctx.model.blocked(ctx.environment) {
        return Some(inert(retest, reason));
    }
    if !interactive || ctx.model.busy.is_some() {
        return Some(retest.opacity(if retesting { 1. } else { DISABLED_OPACITY }));
    }
    let environment = ctx.environment.to_owned();
    let (run, variant) = (ctx.run.id, v.id);
    Some(retest.focusable(true).on_press(move |s: &mut State| {
        s.home.variants.retest(&environment, run, variant);
    }))
}

fn actions(ctx: &Context<'_>, v: &Variant, badge: &str, interactive: bool) -> El {
    let mut actions = strip(6.);
    if let Some(keep) = keep_button(ctx, v, badge, interactive) {
        actions = actions.child(keep);
    }
    actions = actions.child(diff_button(ctx, v, badge, interactive));
    if let Some(retest) = retest_button(ctx, v, badge, interactive) {
        actions = actions.child(retest);
    }
    actions
}

fn heading_row(v: &Variant, badge: &str, won: bool) -> El {
    let mut line = strip(8.)
        .child(
            row()
                .size(20., 20.)
                .center()
                .radius(4.)
                .fill(c(MARK))
                .child(mono(badge, 11., WHITE)),
        )
        .child(heading(v.spec.harness.display_name(), 14.));
    if let Some(model) = &v.spec.model {
        line = line.child(
            label(model.as_str(), 14., MUTED)
                .key(format!("attempt-model-{badge}"))
                .min_w(0.)
                .shrink()
                .truncate_fade()
                .help_when_truncated(model.as_str()),
        );
    }
    line = line.child(space());
    if won {
        line = line.child(label("Winner", 12., GREEN).key(format!("attempt-winner-{badge}")));
    }
    line
}

fn column_width(ctx: &Context<'_>, won: bool) -> f32 {
    let count = f32::from(u16::try_from(ctx.run.variants.len().max(1)).unwrap_or(1));
    let dividers = f32::from(u16::try_from(ctx.run.variants.len().saturating_sub(1)).unwrap_or(0));
    match ctx.active_winner {
        None => ((ctx.available - dividers) / count).max(0.),
        Some(_) if won => (ctx.available * WINNER_SHARE)
            .max(MIN_COLUMN_WIDTH)
            .min(ctx.available),
        Some(_) => 0.,
    }
}

pub(super) fn attempt(ctx: &Context<'_>, index: usize, v: &Variant) -> El {
    let badge = badge_letter(index);
    let won = ctx.active_winner == Some(v.id);
    let keep = ctx.compact || ctx.active_winner.is_none_or(|win| win == v.id);
    let mut body = col()
        .min_w(MIN_COLUMN_WIDTH)
        .h_full()
        .gap(12.)
        .px(8.)
        .py(4.)
        .child(heading_row(v, &badge, won))
        .child(
            col()
                .key(format!("instruction-{}", v.id.0))
                .min_h(20.)
                .max_h(64.)
                .w_full()
                .scroll(ScrollSpec::default())
                .child(
                    label(
                        v.spec
                            .instruction
                            .as_deref()
                            .unwrap_or("No extra instruction"),
                        13.,
                        MUTED,
                    )
                    .wrap_anywhere()
                    .w_full(),
                ),
        )
        .child(metrics(v));
    if let Some(files) = files_list(ctx, v, &badge, keep) {
        body = body.child(files.key(format!("attempt-files-{badge}")));
    }
    body = body
        .child(summary(ctx.run, v).key(format!("attempt-summary-{badge}")))
        .child(actions(ctx, v, &badge, keep).key(format!("attempt-actions-{badge}")));

    if ctx.compact {
        return col()
            .key(format!("attempt-{}", v.id.0))
            .grow(1.)
            .min_w(0.)
            .h_full()
            .child(body);
    }
    let opacity_curve = Curve::tween(
        if keep { FADE_IN_SECS } else { FADE_OUT_SECS },
        Easing::LINEAR,
    );
    col()
        .key(format!("attempt-{}", v.id.0))
        .w(column_width(ctx, won))
        .h_full()
        .opacity(if keep { 1. } else { 0. })
        .opacity_motion(opacity_curve)
        .frame_motion(crate::ui::motion::REFLOW)
        .clip_rounded(0.)
        .child(body)
}
