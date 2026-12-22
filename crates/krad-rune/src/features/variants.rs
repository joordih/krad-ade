mod adapter;
mod attempt;
mod diff;
mod format;
mod launcher;
mod models;
mod state;
mod tasks;
mod toast;
pub(crate) use tasks::TaskQuery;

#[cfg(test)]
use adapter::Ticket;
pub(crate) use adapter::{run, watch, Request, Update};
#[cfg(test)]
use state::Link;
pub(crate) use state::{Model, Notice, OpenChanges, CONFIRM_TIMEOUT};

use crate::{
    runtime::profile::Environment,
    ui::widgets::{
        c, clipped_panel as panel, compact_body, hair, heading, label, sized_button as button,
        space, strip, GOLD, MUTED, SUB,
    },
    State,
};
use attempt::{Context, DIVIDER, MIN_COLUMN_WIDTH};
use format::{badge_letter, format_relative, plural};
use krad_domain::{VariantId, VariantRun, VariantRuns};
use rune::{col, el, row, El};
use std::time::SystemTime;

const UNDO_INK: u32 = 0xa2_bc_ff;
const TOAST_BORDER: u32 = 0x3a_3a3a;
const DISABLED_OPACITY: f32 = 0.4;
const RUN_PADDING: f32 = 12.;
const WIDE_HINT_WIDTH: f32 = 980.;
const WIDE_META_WIDTH: f32 = 820.;
const HINT_PICK: &str = "Apply a winner once all attempts finish";

fn ghost_button(title: &str, key: &str) -> El {
    row()
        .key(key)
        .label(title)
        .role("button")
        .h(30.)
        .center()
        .px(10.)
        .radius(6.)
        .focusable(true)
        .hover(hair())
        .child(label(title, 13., SUB))
}

fn header_status(
    model: &Model,
    env: &Environment,
    runs: &VariantRuns,
    active_winner: Option<VariantId>,
    width: f32,
) -> Option<El> {
    if let Some(text) = toast::busy_text(model, env, runs) {
        return Some(
            label(&text, 12.5, UNDO_INK)
                .key("variants-status")
                .truncate_fade(),
        );
    }
    if let Some(reason) = model.blocked(&env.id) {
        return Some(
            label(reason, 12.5, GOLD)
                .key("variants-status")
                .truncate_fade(),
        );
    }
    (active_winner.is_none() && width > WIDE_HINT_WIDTH)
        .then(|| label(HINT_PICK, 13., MUTED).key("variant-hint"))
}

fn navigation(bar: El, env: &Environment, runs: &VariantRuns, run: &VariantRun) -> El {
    let all = runs.all();
    let Some(i) = all.iter().position(|r| r.id == run.id) else {
        return bar;
    };
    let mut bar = bar;
    if let Some(older) = i.checked_sub(1).and_then(|idx| all.get(idx)) {
        let env_id = env.id.clone();
        let older_id = older.id;
        bar = bar.child(
            ghost_button("Older", "variants-older").on_press(move |s: &mut State| {
                s.home.variants.select_run(env_id.clone(), older_id);
            }),
        );
    }
    if let Some(newer) = all.get(i + 1) {
        let env_id = env.id.clone();
        let newer_id = newer.id;
        bar = bar.child(
            ghost_button("Newer", "variants-newer").on_press(move |s: &mut State| {
                s.home.variants.select_run(env_id.clone(), newer_id);
            }),
        );
    }
    bar
}

fn header(
    model: &Model,
    env: &Environment,
    runs: &VariantRuns,
    run: &VariantRun,
    active_winner: Option<VariantId>,
    width: f32,
) -> El {
    let name = model
        .targets(env)
        .iter()
        .find(|target| target.root == run.base_root)
        .map(|target| target.name.clone())
        .or_else(|| {
            env.groups
                .iter()
                .find(|g| g.root == run.base_root)
                .map(|g| g.name.clone())
        })
        .unwrap_or_else(|| run.base_root.display().to_string());
    let attempts = plural(run.variants.len(), "attempt", "attempts");
    let relative = format_relative(run.created_at, SystemTime::now());
    let meta = format!(
        "Variant run · {} · {attempts} · {relative}",
        run.phase().label()
    );
    let mut bar = strip(10.)
        .h(56.)
        .pl(20.)
        .pr(16.)
        .child(heading(&name, 14.).min_w(0.).truncate_fade().help(name));
    if width > WIDE_META_WIDTH {
        bar = bar.child(label(&meta, 13., MUTED).truncate_fade());
    }
    bar = bar.child(space());
    if let Some(status) = header_status(model, env, runs, active_winner, width) {
        bar = bar.child(status);
    }
    bar = navigation(bar, env, runs, run);
    bar = bar.child(
        ghost_button("New run", "variants-new").on_press(|s: &mut State| {
            s.home.variants.launching = true;
        }),
    );
    if model.busy.is_none() && active_winner.is_some() && run.decision.is_none() {
        bar = bar.child(
            ghost_button("Clear selection", "clear-selection")
                .on_press(|s: &mut State| s.home.variants.reset()),
        );
    }
    let mut title = col().key("variant-heading").child(bar);
    if width <= WIDE_META_WIDTH {
        title = title.child(label(&meta, 13., MUTED).px(20.).mb(6.).truncate_fade());
    }
    title
        .child(
            compact_body(&run.prompt, SUB)
                .wrap()
                .w_full()
                .px(20.)
                .pb(14.),
        )
        .child(el().h(1.).fill(hair()))
}

fn picking_winner(model: &Model, env: &Environment, run: &VariantRun) -> Option<VariantId> {
    match model.busy_on(&env.id) {
        Some(state::Intent::Pick { run: id, winner }) if *id == run.id => Some(*winner),
        _ => None,
    }
}

fn compact_columns(
    ctx: &Context<'_>,
    env: &Environment,
    focus: Option<VariantId>,
    first: VariantId,
) -> (El, El) {
    let run = ctx.run;
    let visible = ctx.active_winner.or(focus).unwrap_or(first);
    let mut tabs = strip(6.).px(20.).mt(12.);
    for (i, v) in run.variants.iter().enumerate() {
        let env_id = env.id.clone();
        let run_id = run.id;
        let vid = v.id;
        tabs = tabs.child(
            button(&badge_letter(i), 30., 12., vid == visible)
                .key(format!("switch-{}", v.id.0))
                .focusable(true)
                .on_press(move |s: &mut State| {
                    s.home.variants.selected = Some((env_id.clone(), run_id));
                    s.home.variants.focus = Some(vid);
                }),
        );
    }
    let mut columns = row()
        .key(format!("variant-run-{}", run.id))
        .grow(1.)
        .min_h(0.)
        .padding(RUN_PADDING);
    if let Some((index, selected)) = run
        .variants
        .iter()
        .enumerate()
        .find(|(_, v)| v.id == visible)
    {
        columns = columns.child(attempt::attempt(ctx, index, selected));
    }
    (tabs, columns)
}

fn wide_columns(ctx: &Context<'_>) -> El {
    let mut columns = row()
        .key(format!("variant-run-{}", ctx.run.id))
        .grow(1.)
        .min_h(0.)
        .padding(RUN_PADDING);
    for (i, v) in ctx.run.variants.iter().enumerate() {
        if i > 0 {
            let divider = el().w(1.);
            columns = columns.child(if ctx.active_winner.is_none() {
                divider.fill(c(DIVIDER))
            } else {
                divider
            });
        }
        columns = columns.child(attempt::attempt(ctx, i, v));
    }
    columns
}

fn with_toast(
    root: El,
    model: &Model,
    env: &Environment,
    runs: &VariantRuns,
    shown: Option<(&VariantRun, Option<VariantId>)>,
    width: f32,
) -> El {
    match toast::toast(model, env, runs, shown, width) {
        Some(toast) => root.child(toast),
        None => root,
    }
}

pub(crate) fn view(
    model: &Model,
    bridge: &crate::runtime::bridge::Bridge,
    env: &Environment,
    width: f32,
) -> El {
    let runs = model.runs(env);
    if let Some(diff) = &model.diff {
        return diff.view(width);
    }
    let current = model.current(env, runs).filter(|_| !model.launching);
    let Some((run, focus, staged)) = current else {
        return launcher::launcher(model, bridge, env, !runs.all().is_empty(), width);
    };
    let active_winner = run
        .decision
        .map(|d| d.winner)
        .or_else(|| picking_winner(model, env, run))
        .or(staged);
    let mut root = panel()
        .key("variant-board")
        .grow(1.)
        .min_w(0.)
        .h_full()
        .child(header(model, env, runs, run, active_winner, width));
    let Some(first) = run.variants.first() else {
        root = root.child(label("No saved attempts", 13., MUTED).padding(20.));
        return with_toast(root, model, env, runs, None, width);
    };
    let variant_count = f32::from(u16::try_from(run.variants.len()).unwrap_or_default());
    let compact = width < 2. * RUN_PADDING + MIN_COLUMN_WIDTH * variant_count;
    let ctx = Context {
        model,
        environment: &env.id,
        run,
        active_winner,
        staged,
        available: (width - 2. * RUN_PADDING).max(0.),
        compact,
    };
    if let Some(winner) = run.decision.and_then(|decision| {
        run.variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.id == decision.winner)
    }) {
        let (index, variant) = winner;
        root = root.child(
            row()
                .key(format!("variant-run-{}", run.id))
                .grow(1.)
                .min_h(0.)
                .padding(RUN_PADDING)
                .child(attempt::attempt(&ctx, index, variant)),
        );
    } else if compact {
        let (tabs, columns) = compact_columns(&ctx, env, focus, first.id);
        root = root.child(tabs).child(columns);
    } else {
        root = root.child(wide_columns(&ctx));
    }
    with_toast(root, model, env, runs, Some((run, staged)), width)
}

impl Model {
    pub(crate) fn open_failed(&mut self) {
        self.close_diff();
        self.notice = Some(Notice::Failed(
            "This worktree is no longer available.".into(),
        ));
    }
}

#[cfg(test)]
#[path = "../../tests/flows/variants_flows/suite.rs"]
mod flow_tests;
#[cfg(test)]
#[path = "../../tests/flows/variants/suite.rs"]
mod tests;
