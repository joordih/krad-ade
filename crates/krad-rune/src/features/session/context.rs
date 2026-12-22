use super::{
    header::{tokens, Metrics, READOUT},
    Frame, Model,
};
use crate::{
    runtime::bridge::Bridge,
    ui::theme::{color, wash},
    ui::tokens::{button, label, mono, DIM, FG, SOFT},
    ui::{
        charts::{fraction, ring as usage_ring},
        Load,
    },
    State,
};
use krad_domain::Spend;
use krad_protocol::{AgentRef, ChatContext};
use rune::{col, el, row, spacer, El, ScrollSpec, Tx};

pub(super) const TAB: &str = "Context";
const REFRESH: &str = "Refresh chat totals";
const LIMIT: usize = 32;
const MINT: u32 = 0x70_d5ae;
const AMBER: u32 = 0xed_b775;

const NEAR_FULL: f32 = 0.85;

#[derive(Default)]
pub(crate) struct History {
    readings: Vec<u64>,
}

impl History {
    pub(crate) fn record(&mut self, context: &ChatContext) {
        let Some(count) = context.tokens else { return };
        if self.readings.last() == Some(&count) {
            return;
        }
        if self.readings.len() == LIMIT {
            self.readings.remove(0);
        }
        self.readings.push(count);
    }

    pub(crate) fn samples(&self) -> &[u64] {
        &self.readings
    }
}

mod accounting;
mod charts;
mod raw;
#[cfg(test)]
mod tests;
use crate::runtime::chat::feed::SharedChat;
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Inspector {
    target: Option<AgentRef>,
    earlier: crate::features::chat::Earlier,
    totals: Load<Spend>,
    snapshot: Option<Arc<SharedChat>>,
    pending: Load<raw::Parts>,
    parts: Arc<raw::Parts>,
    export: raw::Export,
    viewer: Option<raw::Viewer>,
    graph: charts::Graph,
    cache: Vec<u64>,
}

impl Model {
    pub(crate) fn poll_context(&mut self, bridge: &Bridge, tx: &mut Tx) -> bool {
        if !self.context_open() {
            return false;
        }
        let c = self.side.context.get_or_insert_with(Inspector::default);
        let Some(chat) = bridge.context_chat() else {
            if c.target.is_none() {
                return false;
            }
            *c = Inspector::default();
            return true;
        };
        let key = &chat.tail.chat;
        if c.target.as_ref() != Some(key) {
            *c = Inspector {
                target: Some(key.clone()),
                ..Inspector::default()
            };
        }
        let mut changed = c.totals.poll(tx);
        if changed {
            if let Load::Ready(spend) = &c.totals {
                let read = spend.tokens.cache_read;
                if c.cache.last() != Some(&read) {
                    if c.cache.len() == LIMIT {
                        c.cache.remove(0);
                    }
                    c.cache.push(read);
                }
            }
        }
        let earlier = bridge.context_history(chat);
        changed |= earlier != c.earlier;
        c.earlier = earlier;
        changed |= c.poll_parts(tx) | c.export.poll(tx);
        let stale = c.snapshot.as_ref().is_none_or(|old| {
            !Arc::ptr_eq(old, chat)
                && (!chat.state.working
                    || old.tail.from != chat.tail.from
                    || old.state.earlier != chat.state.earlier
                    || old.state.context.tokens != chat.state.context.tokens
                    || old.state.working != chat.state.working)
        });
        if stale
            && c.viewer.is_none()
            && !matches!(c.pending, Load::Pending(_))
            && !matches!(c.totals, Load::Pending(_))
        {
            c.snapshot = Some(chat.clone());
            let source = chat.clone();
            c.pending.start(move || Ok(raw::Parts::from_chat(&source)));
            c.totals = bridge.chat_spend(key);
            tx.wake_after(std::time::Duration::from_millis(32));
            return true;
        }
        changed
    }
}

fn toggle(s: &mut State, tx: &mut Tx) {
    s.home.dismiss_attention();
    let is_open = s.home.detail.toggle_context();
    tx.focus(if is_open { TAB } else { READOUT }, true);
}

pub(super) fn ratio(metrics: Metrics) -> Option<f32> {
    Some(accounting::share_of(
        metrics.tokens?,
        metrics.window.filter(|&n| n > 0)?,
    ))
}

pub(super) fn tint(share: f32) -> u32 {
    if share >= NEAR_FULL {
        AMBER
    } else {
        MINT
    }
}

pub(super) fn trigger(mut readout: El, metrics: Metrics) -> El {
    let mut name = metrics.tokens.map_or_else(
        || "Context".into(),
        |used| format!("Context · {used} tokens"),
    );
    if let Some(share) = ratio(metrics) {
        let percent = accounting::percent(share);
        name.push_str(" · ");
        name.push_str(&percent);
        readout = readout.child(mono(percent, 12., tint(share)));
    }
    readout
        .center_y()
        .role("button")
        .label(name)
        .help("View context")
        .focusable(true)
        .press_on_return()
        .px(6.)
        .h(28.)
        .radius(6.)
        .hover_fill(wash().alpha(0.06))
        .on_press(toggle)
}

fn overview(c: &Inspector, metrics: Metrics, width: f32) -> El {
    let mut line = row().key("context-window").center_y().gap(7.);
    if let Some(share) = ratio(metrics) {
        line = line
            .child(usage_ring(&[(share, tint(share))], 15.))
            .child(label(accounting::percent(share), 16., FG));
    }
    let usage = metrics.tokens.map_or_else(
        || "No figures from the provider".into(),
        |n| {
            metrics
                .window
                .filter(|&w| w > 0)
                .map_or_else(|| tokens(n), |w| format!("{} / {}", tokens(n), tokens(w)))
        },
    );
    line = line.child(
        label(usage, 13., SOFT)
            .key("context-usage")
            .shrink()
            .truncate(),
    );
    if let Load::Ready(spend) = &c.totals {
        let t = spend.tokens;
        let prompt = t
            .input
            .saturating_add(t.cache_read)
            .saturating_add(t.cache_write);
        if prompt > 0 && width > 470. {
            line = line.child(
                label(
                    format!("· Cache hits {:.2}%", fraction(t.cache_read, prompt) * 100.),
                    12.,
                    DIM,
                )
                .key("context-cache-hit")
                .help("Whole conversation"),
            );
        }
    }
    line.child(spacer().key("context-actions-space"))
        .child(
            button(raw::OPEN)
                .px(6.)
                .h(24.)
                .child(label("Raw", 12., SOFT))
                .press_on_return()
                .on_press(raw::open),
        )
        .children(raw::download(c, None))
        .child(
            button(REFRESH)
                .size(24., 24.)
                .child(label("↻", 16., SOFT))
                .on_press(|s: &mut State| {
                    if let Some(c) = &mut s.home.detail.side.context {
                        c.snapshot = None;
                    }
                }),
        )
}
fn earlier_control(c: &Inspector) -> Option<El> {
    use crate::features::chat::Earlier;
    let key = c.target.clone()?;
    match c.earlier {
        Earlier::None | Earlier::Local => None,
        Earlier::Loading => {
            Some(label("Loading earlier messages…", 12., DIM).key("context-loading"))
        }
        Earlier::Available => Some(
            button("Load earlier context")
                .h(26.)
                .px(8.)
                .child(label("Load earlier messages", 12., SOFT))
                .press_on_return()
                .on_press(move |s: &mut State| s.home.bridge.request_earlier(&key)),
        ),
    }
}

pub(super) fn view(c: &Inspector, frame: &Frame<'_>, width: f32) -> El {
    let share = ratio(frame.metrics).unwrap_or_default();
    let mut body = col()
        .key("context-content")
        .grow(1.)
        .min_h(0.)
        .padding(16.)
        .gap(10.)
        .scroll(ScrollSpec::default())
        .child(overview(c, frame.metrics, width))
        .children(c.viewer.is_none().then(|| c.export.status()).flatten());
    let groups = accounting::groups(&c.parts, frame.metrics.tokens);
    body = body
        .child(charts::capacity(&groups, share, width - 32.).key("context-capacity"))
        .children(earlier_control(c));
    if !groups.is_empty() {
        body = body
            .child(label("Context used", 12., SOFT).key("context-map-title"))
            .child(charts::map(&groups, width - 32.).key("context-map"));
    }
    if !frame.samples.is_empty() {
        body = body.child(charts::history(c, frame.samples).key("context-history"));
    }
    if !groups.is_empty() {
        body = body.child(
            charts::details(
                &groups,
                width - 32.,
                accounting::note(&c.parts, frame.metrics.tokens),
            )
            .key("context-details"),
        );
    }
    if let Load::Ready(spend) = &c.totals {
        if !spend.tokens.is_empty() {
            body = body.child(charts::totals(*spend, width - 32.).key("context-totals"));
        }
    }
    if let Load::Failed(reason) = &c.totals {
        body = body.child(label(reason, 12., DIM).key("context-totals-error").wrap());
    }
    body
}

#[cfg(debug_assertions)]
impl Model {
    pub(crate) fn snapshot_context(&mut self, chat: &SharedChat, raw: bool) {
        let mut spend = Spend::default();
        spend.tokens.input = 36_122;
        spend.tokens.output = 5_836;
        spend.tokens.cache_read = 7_800;
        let mut c = Inspector {
            parts: Arc::new(raw::Parts::from_chat(chat)),
            totals: Load::Ready(spend),
            ..Inspector::default()
        };
        if raw {
            raw::show_all(&mut c);
        }
        if !self.context_open() {
            self.toggle_context();
        }
        self.side.context = Some(c);
    }
}
