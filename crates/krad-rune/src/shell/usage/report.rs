use super::{
    charts, color, environments, label, remaining, source_name, span, status, target, tone, ui,
    AgentPreset, Load, Model, Panel, SpendRow, SpendSource, State, Tab, UsageShown, UsageWindow,
    WarnPercent, MUTED, SECONDARY,
};
use crate::ui::theme::wash;
use krad_domain::Spend;
use rune::{col, row, spacer, text, El, ScrollSpec, TextStyle};
use std::time::SystemTime;

fn heading(h: AgentPreset, env: &str) -> El {
    let line = row()
        .items_center()
        .gap(9.)
        .child(ui::provider::mark(h.display_name()));
    line.child(label(source_name(&SpendSource::Provider(h)), ui::INK))
        .child(spacer())
        .child(label(env, MUTED).min_w(0.).truncate())
}
fn card() -> El {
    col()
        .padding(16.)
        .gap(12.)
        .fill(color(ui::BACKDROP))
        .radius(12.)
        .border(1., wash().alpha(0.1))
}
fn metric(value: String) -> El {
    text(value)
        .font(TextStyle::new(28., 600.))
        .color(color(ui::INK))
}
fn window(w: &UsageWindow, warn: WarnPercent, stale: bool) -> El {
    let left = if w.limited {
        0
    } else {
        100_u16.saturating_sub(w.used)
    };
    let title = span(&w.span);
    let name = w
        .scope
        .as_ref()
        .map_or_else(|| title.clone(), |scope| format!("{title} · {scope}"));
    let tint = if stale { MUTED } else { tone(w, warn) };
    let mut detail = col()
        .min_w(0.)
        .gap(4.)
        .child(label(&name, ui::INK))
        .child(label(&format!("{}% used", w.used), SECONDARY));
    if let Some(reset) = w.resets_at {
        let time = reset.left(SystemTime::now());
        let reset = if time.is_zero() {
            "Resets now".into()
        } else {
            format!("Resets in {}", remaining(time))
        };
        detail = detail.child(label(&reset, SECONDARY));
    }
    row()
        .items_center()
        .gap(14.)
        .role("group")
        .label(format!("{name} · {left}% left"))
        .child(charts::capacity(left, tint))
        .child(detail)
}
fn provider(
    h: AgentPreset,
    env: &str,
    entry: Option<&UsageShown>,
    warn: WarnPercent,
    width: f32,
) -> El {
    let mut block = card().w(width).child(heading(h, env));
    let reading = entry.and_then(|e| e.reading.as_ref());
    let Some(plan) = reading.and_then(|r| r.usage()) else {
        return block.child(label(status(entry), SECONDARY));
    };
    let stale =
        reading.is_some_and(|r| r.failure().is_some()) || entry.is_some_and(|e| e.note.is_some());
    if stale {
        block = block.child(label(
            &format!("{} · Showing the last reading", status(entry)),
            SECONDARY,
        ));
    }
    if let Some(name) = &plan.plan {
        block = block.child(label(name, SECONDARY));
    }
    if let Some(alert) = plan.live_alert(SystemTime::now()) {
        block = block.child(label(
            match alert.status {
                krad_domain::LimitStatus::Reached => "Limit reached",
                krad_domain::LimitStatus::Warning => "Near limit",
            },
            ui::WAITING,
        ));
    }
    if plan.windows.is_empty() {
        block = block.child(label("No limits reported", SECONDARY));
    }
    for w in plan.ranked() {
        block = block.child(window(w, warn, stale));
    }
    block
}
fn limits(m: &Model, width: f32, mut list: El) -> El {
    let Some(active) = target(m) else {
        return list.child(label("Choose an environment to see limits.", SECONDARY));
    };
    let mut seen = std::collections::HashSet::new();
    seen.insert(m.bridge.workspace_host(&active.id));
    let wide = width >= 680.;
    let width = if wide { (width - 14.) / 2. } else { width };
    let mut cards = Vec::new();
    let mut warn = krad_domain::PlanUsageSettings::default().warn_at;
    if let Some((threshold, entries)) = m.bridge.usage(&active.id) {
        warn = threshold;
        if m.usage.environment.is_none() && environments(m).len() > 1 {
            list = list.child(label(
                &format!(
                    "Refreshing {} · Other machines show their last reading",
                    active.name
                ),
                SECONDARY,
            ));
        }
        for (h, entry) in entries {
            if m.usage
                .provider
                .is_none_or(|selected| selected == SpendSource::Provider(h))
            {
                cards.push(provider(h, &active.name, entry, warn, width));
            }
        }
    }
    if m.usage.environment.is_none() {
        for env in environments(m) {
            if !seen.insert(m.bridge.workspace_host(&env.id)) {
                continue;
            }
            for (h, entry) in m.bridge.cached_usage(&env.id) {
                if m.usage
                    .provider
                    .is_none_or(|selected| selected == SpendSource::Provider(h))
                {
                    cards.push(provider(
                        h,
                        &format!("{} · Cached", env.name),
                        Some(&entry),
                        warn,
                        width,
                    ));
                }
            }
        }
    }
    if cards.is_empty() {
        return list.child(label(
            "No subscription limits available for this selection.",
            SECONDARY,
        ));
    }
    list = list.child(label("Remaining capacity", SECONDARY));
    let mut cards = cards.into_iter();
    while let Some(first) = cards.next() {
        let mut line = row().gap(14.).child(first);
        if wide {
            if let Some(second) = cards.next() {
                line = line.child(second);
            }
        }
        list = list.child(line);
    }
    list
}
fn source_heading(r: &SpendRow) -> El {
    match r.source {
        SpendSource::Provider(h) => heading(h, &r.environment),
        other => label(
            &format!("{} · {}", source_name(&other), r.environment),
            SECONDARY,
        ),
    }
}

const ENTRY_HEIGHT: f32 = 36.;
const ENTRY_GAP: f32 = 16.;

pub(super) struct Breakdown {
    indices: Vec<usize>,
    total: Spend,
    caption: &'static str,
}

impl Breakdown {
    fn build(panel: &Panel, rows: &[SpendRow]) -> Self {
        let mut indices: Vec<_> = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                panel
                    .environment
                    .as_ref()
                    .is_none_or(|id| *id == r.environment)
                    && panel.provider.is_none_or(|source| source == r.source)
            })
            .map(|(i, _)| i)
            .collect();
        indices.sort_by_key(|&i| {
            let row = &rows[i];
            let value = if panel.tab == Tab::Cost {
                row.spent.cost.nanos()
            } else {
                row.spent.tokens.total()
            };
            (
                std::cmp::Reverse(value),
                source_name(&row.source),
                row.environment.as_str(),
            )
        });
        let total = indices.iter().map(|&i| rows[i].spent).sum();
        let caption = match panel.provider {
            Some(SpendSource::Closed) => "Provider unavailable for closed chats",
            None if indices
                .iter()
                .any(|&i| rows[i].source == SpendSource::Closed) =>
            {
                "Includes closed chats"
            }
            _ => "Across current chats",
        };
        Self {
            indices,
            total,
            caption,
        }
    }

    fn entry<'a>(&self, rows: &'a [SpendRow], position: usize) -> Option<&'a SpendRow> {
        rows.get(*self.indices.get(position)?)
    }
}

fn entry(panel: &Panel, position: usize, width: f32) -> El {
    let (Some(index), Some(rows)) = (panel.breakdown.get(), &panel.spend) else {
        return rune::el();
    };
    let Some(r) = index.entry(rows, position) else {
        return rune::el();
    };
    col()
        .key(format!("usage-entry-{position}"))
        .h(ENTRY_HEIGHT)
        .gap(8.)
        .child(
            row()
                .items_center()
                .gap(16.)
                .child(source_heading(r).grow(1.).min_w(0.))
                .child(crate::ui::tokens::mono(
                    charts::value(r.spent, panel.tab),
                    13.,
                    ui::INK,
                )),
        )
        .child(charts::comparison(r.spent, index.total, panel.tab, width))
}

fn spend(m: &Model, mut list: El, width: f32) -> El {
    let panel = &m.usage;
    if let Load::Failed(message) = &panel.request {
        list = list.child(label(message, SECONDARY));
        if panel.spend.is_none() {
            return list;
        }
        list = list.child(label("Showing the last report", MUTED));
    }
    let Some(rows) = &panel.spend else {
        return list.child(label("Loading chat usage…", SECONDARY));
    };
    let index = panel
        .breakdown
        .get_or_init(|| Breakdown::build(panel, rows));
    let Some(first) = index.entry(rows, 0) else {
        return list.child(label(
            "No chat usage recorded for this selection.",
            SECONDARY,
        ));
    };
    let total = index.total;
    let title = if panel.tab == Tab::Cost {
        "Recorded cost"
    } else {
        "Total tokens"
    };
    let mut summary = if width < 600. {
        col()
    } else {
        row().items_center()
    };
    let total_label = col()
        .grow(1.)
        .gap(5.)
        .child(label(title, SECONDARY))
        .child(metric(charts::value(total, panel.tab)))
        .child(label(index.caption, MUTED));
    summary = summary.gap(20.).child(total_label);
    if panel.tab == Tab::Tokens {
        summary = summary.child(charts::breakdown(total).w((width - 40.).clamp(0., 330.)));
    } else if !total.cost.is_zero() {
        summary = summary.child(
            col()
                .gap(5.)
                .child(label("Largest contributor", SECONDARY))
                .child(source_heading(first))
                .child(label(&first.spent.cost.to_string(), ui::INK)),
        );
    }
    list = list
        .child(card().child(summary))
        .child(label("Share by provider and environment", SECONDARY));
    list.child(
        col()
            .key("usage-entries")
            .growth(rune::GrowthSpec::default())
            .w_full()
            .gap(ENTRY_GAP)
            .virtual_rows_version(index.indices.len())
            .virtual_rows(
                index.indices.len(),
                ENTRY_HEIGHT,
                |_: &State, position| format!("usage-entry-{position}").into(),
                move |s: &State, position| entry(&s.home.usage, position, width),
            ),
    )
}
pub(super) fn body(m: &Model, width: f32) -> El {
    let inset = 20.;
    let content = (width - 2. * inset - 12.).max(0.);
    let list = col()
        .key("usage-report")
        .grow(1.)
        .min_h(0.)
        .px(inset)
        .py(20.)
        .gap(16.)
        .scroll(ScrollSpec::default());
    if m.usage.tab == Tab::Limits {
        limits(m, content, list)
    } else {
        spend(m, list, content)
    }
}
