use super::accounting::{percent, share_of, Group, NAMES, REST};
use super::{
    button, col, color, el, fraction, label, mono, raw, row, spacer, tokens, wash, El, Inspector,
    State, DIM, FG, NEAR_FULL, SOFT,
};
use crate::ui::glyphs::{Glyph, Mark};

const COLORS: [u32; 9] = [
    0xb2_8299, 0x89_99ce, 0x76_a6a7, 0x83_8387, 0xc4_9a6c, 0x8f_ae7b, 0xa5_8bc4, 0xc0_7f7a,
    0x6f_9fc4,
];
const SETUP_ICON: Mark = Mark::new(Glyph::Sliders, "M3 3h10v10H3zM6 6h4v4H6z");
const ICONS: [Mark; 4] = [
    Mark::new(Glyph::Chat, "M2 3h12v8H7l-4 3v-3H2z"),
    Mark::new(Glyph::Sparkle, "M8 1l2 5 5 2-5 2-2 5-2-5-5-2 5-2z"),
    Mark::new(Glyph::List, "M2 2h3v3H2zM8 3.5h6M2 10h3v3H2zM8 11.5h6"),
    Mark::new(Glyph::More, "M2 8h2M7 8h2M12 8h2"),
];
pub(super) fn tint(index: usize) -> u32 {
    let own = COLORS.len() - REST - 1;
    if index > REST {
        COLORS[REST + 1 + (index - REST - 1) % own]
    } else {
        COLORS[index]
    }
}

fn mark(index: usize) -> Mark {
    ICONS.get(index).copied().unwrap_or(SETUP_ICON)
}

fn link(index: usize) -> String {
    format!("context-link-{index}")
}

fn inspect(item: El, index: usize) -> El {
    if index >= REST {
        return item;
    }
    item.role("button")
        .label(format!("View raw · {}", NAMES[index]))
        .focusable(true)
        .press_on_return()
        .on_press(raw::category(index))
}
#[derive(Default, Clone, Copy, PartialEq)]
pub(super) enum Graph {
    #[default]
    Added,
    Total,
    Cache,
}
pub(super) fn capacity(groups: &[Group], share: f32, width: f32) -> El {
    let mut line = row().h(4.).radius(2.).fill(wash().alpha(0.1));
    for g in groups {
        line = line.child(
            el().key(format!("context-capacity-{}", g.index))
                .hover_group_shared(link(g.index))
                .size(width * share * g.share, 4.)
                .child(
                    el().w_full()
                        .h_full()
                        .fill(color(tint(g.index)))
                        .group_fill(color(FG)),
                ),
        );
    }
    line.child(
        el().absolute(width * NEAR_FULL, 0.)
            .size(1., 4.)
            .fill(wash().alpha(0.6)),
    )
}
pub(super) fn map(groups: &[Group], width: f32) -> El {
    let mut blocks = row()
        .padding(4.)
        .gap(2.)
        .radius(7.)
        .fill(wash().alpha(0.05))
        .border(1., wash().alpha(0.07));
    for g in groups {
        let w = (width
            - 10.
            - 2. * f32::from(u8::try_from(groups.len().saturating_sub(1)).unwrap_or_default()))
            * g.share;
        let title = g.name.as_str();
        let mut block = col()
            .group_fill(color(tint(g.index)).alpha(0.4))
            .w(w)
            .h(88.)
            .radius(4.)
            .fill(color(tint(g.index)).alpha(0.24))
            .help(format!(
                "{title} · {} · {} tokens",
                percent(g.share),
                g.count
            ));
        if w > 48. {
            block = block
                .padding(8.)
                .child(
                    row()
                        .center_y()
                        .gap(5.)
                        .child(crate::ui::tokens::icon(mark(g.index), 13., SOFT))
                        .children((w >= 112.).then(|| {
                            label(title.to_owned(), 12., FG)
                                .min_w(0.)
                                .shrink()
                                .truncate()
                        })),
                )
                .child(spacer())
                .child(
                    row()
                        .center_y()
                        .gap(6.)
                        .child(label(percent(g.share), 15., FG))
                        .children((w > 105.).then(|| mono(tokens(g.count), 11., SOFT))),
                );
        } else if w >= 22. {
            block = block
                .center()
                .child(crate::ui::tokens::icon(mark(g.index), 13., SOFT));
        }
        let block = el()
            .key(format!("context-tile-{}", g.index))
            .hover_group_shared(link(g.index))
            .size(w, 88.)
            .child(block);
        blocks = blocks.child(if w >= 28. {
            inspect(block, g.index)
        } else {
            block
        });
    }
    blocks
}
pub(super) fn totals(t: krad_domain::Spend, width: f32) -> El {
    let t = t.tokens;
    let groups = [t.input, t.output, t.cache_read, t.cache_write]
        .into_iter()
        .enumerate()
        .zip(["Input", "Output", "Cache read", "Cache write"])
        .map(|((index, count), name)| Group {
            index,
            name: name.into(),
            count,
            share: share_of(count, t.total()),
        })
        .collect::<Vec<_>>();
    table(&groups, width, "Whole conversation", false)
}
fn table(groups: &[Group], width: f32, heading: &str, interactive: bool) -> El {
    let mut table = col().radius(7.).border(1., wash().alpha(0.09));
    for g in groups {
        let shade = color(tint(g.index));
        let w = (width * 0.19).min(110.);
        let mut meter = el().size(w * g.share, 3.).radius(2.).fill(shade);
        if interactive {
            meter = meter.group_fill(color(FG));
        }
        let entry = row()
            .h(29.)
            .px(10.)
            .center_y()
            .gap(8.)
            .hover_fill(wash().alpha(0.06))
            .child(if interactive {
                crate::ui::tokens::icon(mark(g.index), 13., tint(g.index))
            } else {
                el().size(6., 6.).radius(2.).fill(shade)
            })
            .child(
                label(g.name.clone(), 13., SOFT)
                    .min_w(0.)
                    .shrink()
                    .truncate(),
            )
            .child(spacer())
            .child(
                el().size(w, 3.)
                    .radius(2.)
                    .fill(wash().alpha(0.1))
                    .child(meter),
            )
            .child(mono(tokens(g.count), 12., FG).w(49.))
            .child(label(percent(g.share), 11., DIM).w(38.));
        table = table.child(if interactive {
            let item = el()
                .hover_group_shared(link(g.index))
                .key(format!("context-category-{}", g.index))
                .child(entry.w_full().group_fill(wash().alpha(0.06)));
            inspect(item, g.index)
        } else {
            entry
        });
    }
    col().gap(6.).child(label(heading, 12., SOFT)).child(table)
}
pub(super) fn details(groups: &[Group], width: f32, note: String) -> El {
    table(groups, width, "This session", true)
        .child(label(note, 11., DIM).key("context-estimate").wrap())
}
pub(super) fn history(c: &Inspector, samples: &[u64]) -> El {
    let mut header = row()
        .center_y()
        .child(label("History", 12., SOFT))
        .child(spacer());
    for (mode, title) in [
        (Graph::Added, "Added"),
        (Graph::Total, "Total"),
        (Graph::Cache, "Cache"),
    ] {
        header = header.child(
            button(title)
                .px(5.)
                .h(22.)
                .child(label(title, 11., if c.graph == mode { FG } else { DIM }))
                .on_press(move |s: &mut State| {
                    if let Some(c) = &mut s.home.detail.side.context {
                        c.graph = mode;
                    }
                }),
        );
    }
    let values = match c.graph {
        Graph::Total => samples.to_vec(),
        Graph::Cache => c.cache.clone(),
        Graph::Added => samples
            .iter()
            .enumerate()
            .map(|(i, n)| {
                if i == 0 {
                    *n
                } else {
                    n.saturating_sub(samples[i - 1])
                }
            })
            .collect(),
    };
    let peak = values.iter().copied().max().unwrap_or_default();
    let mut bars = row().gap(2.).h(40.);
    for (i, &n) in values.iter().enumerate() {
        bars = bars.child(
            col()
                .key(format!("context-bar-{i}"))
                .grow(1.)
                .max_w(28.)
                .help(format!("#{} · {n} tokens", i + 1))
                .child(spacer())
                .child(
                    el().w_full()
                        .h((40. * fraction(n, peak)).max(1.))
                        .radius(1.)
                        .fill(wash().alpha(0.37)),
                ),
        );
    }
    let mut plot = col()
        .gap(4.)
        .padding(8.)
        .radius(7.)
        .border(1., wash().alpha(0.06))
        .fill(wash().alpha(0.045));
    if let Some(first) = values.first() {
        plot = plot.child(bars).child(
            row()
                .child(label(format!("#1 · {}", tokens(*first)), 10., DIM))
                .child(spacer())
                .child(label(
                    format!(
                        "#{} · {}",
                        values.len(),
                        tokens(values.last().copied().unwrap_or_default())
                    ),
                    10.,
                    DIM,
                )),
        );
    } else {
        plot = plot.child(label("No cache reads yet", 12., DIM));
    }
    col().gap(5.).child(header).child(plot)
}
