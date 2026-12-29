use super::{
    format::{harness_key, plural},
    ghost_button,
    state::{Intent, Model},
    DISABLED_OPACITY, TOAST_BORDER,
};
use crate::{
    runtime::profile::Environment,
    ui::field::growing,
    ui::widgets::{
        c, clipped_panel as panel, dot, font, hair, heading, label, sized_button as button, space,
        strip, ACTIVE, DARK, GOLD, GREEN, MUTED, SUB, WHITE,
    },
    State,
};
use krad_domain::{AgentPreset, MIN_VARIANTS};
use rune::{col, el, text_input, El, ScrollSpec};

pub(super) const FORM: &str = "variant-form";
const LAUNCHER_WIDTH: f32 = 640.;
const PROMPT_HEIGHT: f32 = 96.;
const PROMPT_PADDING: f32 = 12.;
const LAUNCHER_HARNESSES: [AgentPreset; 3] = [
    AgentPreset::ClaudeCode,
    AgentPreset::Codex,
    AgentPreset::Opencode,
];

fn chip(key: String, title: &str, selected: bool) -> El {
    strip(8.)
        .key(key)
        .label(title)
        .role("button")
        .focusable(true)
        .h(32.)
        .px(12.)
        .radius(6.)
        .fill(c(if selected { ACTIVE } else { DARK }))
        .border(1., if selected { c(TOAST_BORDER) } else { hair() })
        .hover(hair())
        .child(dot(if selected { GREEN } else { MUTED }))
        .child(label(title, 13., if selected { WHITE } else { SUB }))
}

fn harness_chips(model: &Model) -> El {
    let full = model.attempts.len() >= krad_domain::MAX_VARIANTS;
    let mut chips = strip(8.);
    for harness in LAUNCHER_HARNESSES {
        let add = ghost_button(
            &format!("+ {}", harness.display_name()),
            harness_key(harness),
        );
        chips = chips.child(if full {
            add.opacity(DISABLED_OPACITY).focusable(false)
        } else {
            add.on_press(move |s: &mut State, tx: &mut rune::Tx| {
                tx.instant();
                s.home.variants.add_attempt(harness);
            })
        });
    }
    chips
}

fn group_chips(model: &Model, env: &Environment) -> El {
    let chosen = model.chosen_group(env).map(|target| target.id);
    let targets = model.targets(env);
    if targets.is_empty() {
        return label("No projects reported by the runtime yet", 13., MUTED);
    }
    let mut chips = strip(8.);
    for target in targets {
        let id = target.id;
        chips = chips.child(
            chip(
                format!("variant-group-{}", id.0),
                &target.name,
                chosen == Some(id),
            )
            .help(target.root.display().to_string())
            .on_press(move |s: &mut State| {
                if chosen != Some(id) {
                    s.home.variants.tasks.clear();
                }
                s.home.variants.group = Some(id);
            }),
        );
    }
    chips
}

fn status(model: &Model, env: &Environment) -> (String, u32) {
    if let Some(reason) = model.blocked(&env.id) {
        return (reason.to_owned(), GOLD);
    }
    let count = model.attempts.len();
    if count < MIN_VARIANTS {
        return (
            format!("Add at least {MIN_VARIANTS} attempts to compare"),
            MUTED,
        );
    }
    (
        format!(
            "{} · isolated worktrees",
            plural(count, "attempt", "attempts")
        ),
        MUTED,
    )
}

fn start_button(model: &Model, env: &Environment) -> El {
    let starting = matches!(model.busy_on(&env.id), Some(Intent::Start));
    let title = if starting {
        "Starting…"
    } else {
        "Start variant run"
    };
    let ready = model.can_start()
        && model.can_act(&env.id)
        && model
            .chosen_group(env)
            .is_some_and(|group| model.tasks.ready(&env.id, group.id));
    let start = button(title, 34., 14., ready || starting).key("start-variant-run");
    if !ready {
        return if starting {
            start
        } else {
            start.opacity(DISABLED_OPACITY)
        };
    }
    let environment = env.id.clone();
    let group = model.chosen_group(env).map(|target| target.id);
    start.focusable(true).on_press(move |s: &mut State| {
        s.home.variants.start(&environment, group);
    })
}

fn actions(model: &Model, env: &Environment, cancellable: bool) -> El {
    let (text, ink) = status(model, env);
    let mut footer = strip(12.)
        .child(label(&text, 13., ink).min_w(0.).shrink().truncate_fade())
        .child(space());
    if cancellable {
        footer = footer.child(ghost_button("Cancel", "cancel-variant-run").on_press(
            |s: &mut State| {
                s.home.variants.tasks.clear();
                s.home.variants.launching = false;
                s.home.variants.picker = None;
            },
        ));
    }
    col()
        .items_center()
        .w_full()
        .child(el().h(1.).w_full().fill(hair()))
        .child(
            footer
                .w_full()
                .max_w(LAUNCHER_WIDTH)
                .px(24.)
                .py(12.)
                .child(start_button(model, env)),
        )
}

fn card(model: &Model, bridge: &crate::runtime::bridge::Bridge, env: &Environment) -> El {
    if matches!(model.busy_on(&env.id), Some(Intent::Start)) {
        return label("Preparing isolated worktrees…", 14., SUB).padding(24.);
    }
    let prompt_input = growing(
        text_input(&model.draft, font(14., 400.).lh(20.))
            .key("variant-prompt")
            .label("Variant prompt")
            .placeholder("Describe the task every variant will attempt…", c(MUTED))
            .color(c(WHITE))
            .return_inserts_newline(true)
            .px(PROMPT_PADDING)
            .pb(PROMPT_PADDING)
            .on_edit(|s: &mut State| &mut s.home.variants.draft),
        PROMPT_HEIGHT,
        PROMPT_PADDING,
    )
    .radius(8.)
    .fill(c(DARK))
    .border(1., hair());
    col()
        .w_full()
        .max_w(LAUNCHER_WIDTH)
        .px(24.)
        .py(12.)
        .gap(12.)
        .child(
            label(
                "Compare models in isolated worktrees. Leave a model blank to use its default.",
                13.,
                MUTED,
            )
            .wrap()
            .w_full(),
        )
        .child(
            col()
                .gap(8.)
                .child(label("Project", 12.5, SUB))
                .child(group_chips(model, env)),
        )
        .child(prompt_input)
        .child(
            col()
                .gap(8.)
                .child(
                    strip(8.)
                        .child(label("Attempts", 12.5, SUB))
                        .child(harness_chips(model)),
                )
                .child(super::models::fields(model, bridge, env.local)),
        )
        .child(super::tasks::view(model, env))
}

pub(super) fn launcher(
    model: &Model,
    bridge: &crate::runtime::bridge::Bridge,
    env: &Environment,
    has_runs: bool,
    width: f32,
) -> El {
    let caption = if has_runs {
        "Start another run in this workspace"
    } else {
        "No saved variant runs in this workspace"
    };
    let body = col().grow(1.).min_h(0.).w_full().child(
        col()
            .grow(1.)
            .min_h(0.)
            .w_full()
            .key(FORM)
            .scroll(ScrollSpec::default())
            .items_center()
            .pt(12.)
            .child(card(model, bridge, env)),
    );
    let body = super::with_toast(body, model, env, model.runs(env), None, width);
    panel()
        .grow(1.)
        .min_w(0.)
        .h_full()
        .child(
            strip(10.)
                .h(56.)
                .px(20.)
                .child(heading("Variants", 14.))
                .child(label(caption, 13., MUTED).truncate_fade()),
        )
        .child(el().h(1.).fill(hair()))
        .child(body)
        .child(actions(model, env, has_runs))
}
