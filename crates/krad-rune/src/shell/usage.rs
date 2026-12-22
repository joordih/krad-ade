pub(super) mod charts;
mod controls;
mod report;
use super::{Load, Menu, Model};
use crate::{
    runtime::bridge::{SpendRow, SpendSource},
    ui::theme::color,
    ui::{self, MUTED, ONLINE, SECONDARY, WAITING},
    State,
};
use krad_domain::{
    AgentPreset, UsageFailure, UsageIndicator, UsageWindow, WarnPercent, WindowSpan,
};
use krad_protocol::{UsageNote, UsageShown};
use rune::{col, el, text, El, Icon, TextStyle, Tx};
use std::time::{Duration, Instant};

pub(super) const TITLE: &str = "Usage";

const REFRESH: &str = "Refresh usage";

const MINUTE: Duration = Duration::from_secs(60);
static REFRESH_ICON: Icon = Icon::svg(
    "usage-refresh",
    r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"><path d="M3 8a5 5 0 1 0 1.5-3.5M3 2.5v3h3"/></svg>"#,
);

pub(super) static ICON: Icon = Icon::svg(
    "usage-chart",
    r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><path d="M3 13V9m5 4V3m5 10V6"/></svg>"#,
);

#[derive(Default, PartialEq, Clone, Copy)]
enum Tab {
    Cost,
    Tokens,
    #[default]
    Limits,
}
#[derive(PartialEq, Clone, Copy)]
enum Filter {
    Environment,
    Provider,
}
#[derive(Default)]
pub(super) struct Panel {
    tab: Tab,
    environment: Option<String>,
    provider: Option<SpendSource>,
    chooser: Option<Filter>,
    spend: Option<Vec<SpendRow>>,
    request: Load<Vec<SpendRow>>,
    expires: Option<Instant>,
    breakdown: std::cell::OnceCell<report::Breakdown>,
    next: Option<Instant>,
}

fn source_name(source: &SpendSource) -> &str {
    match source {
        SpendSource::Provider(AgentPreset::Acp(id)) => id.as_str(),
        SpendSource::Provider(harness) => harness.display_name(),
        SpendSource::Unknown => "Unknown provider",
        SpendSource::Closed => "Closed chats",
    }
}

fn environments(m: &Model) -> &[super::Environment] {
    match &m.profile {
        Load::Ready(p) => &p.environments,
        _ => &[],
    }
}
fn target(m: &Model) -> Option<&super::Environment> {
    let Load::Ready(p) = &m.profile else {
        return None;
    };
    if let Some(id) = &m.usage.environment {
        p.environments.iter().find(|e| e.id == *id)
    } else {
        p.environments.get(p.active)
    }
}

impl Model {
    pub(super) fn toggle_usage(&mut self) {
        self.usage.chooser = None;
        if self.menu != Menu::Usage && matches!(self.usage.request, Load::Failed(_)) {
            self.usage.expires = None;
        }
        self.menu = if self.menu == Menu::Usage {
            Menu::Closed
        } else {
            Menu::Usage
        };
        self.place_limits();
        if self.menu == Menu::Usage {
            self.bridge.renew_usage();
        }
    }

    fn keeps_usage_ready(&self) -> bool {
        self.menu == Menu::Usage || self.bridge.usage_indicator() == Some(UsageIndicator::Shown)
    }

    fn place_limits(&mut self) {
        let id = self
            .keeps_usage_ready()
            .then(|| target(self))
            .flatten()
            .filter(|e| e.local || self.ssh_ready(e))
            .map(|e| e.id.clone());
        self.bridge.place_usage(id.as_deref());
    }

    pub(super) fn sync_usage(&mut self, tx: &mut Tx) -> bool {
        if self.menu == Menu::Usage
            && matches!(self.profile, Load::Ready(_))
            && self.usage.environment.is_some()
            && target(self).is_none()
        {
            self.usage.environment = None;
            self.usage.provider = None;
            self.usage.breakdown.take();
        }
        self.place_limits();
        let now = Instant::now();
        let settled = self.usage.finish_request(tx, now);
        if self.menu != Menu::Usage || self.usage.tab != Tab::Limits {
            self.usage.next = None;
            if self.menu != Menu::Usage {
                self.prepare_spend(tx, now);
                return false;
            }
            return settled || self.usage.sync_spend(&self.bridge, tx, now);
        }
        let due = self.usage.next.is_some_and(|time| time <= now);
        if due || self.usage.next.is_none() {
            self.usage.next = Some(now + MINUTE);
        }
        if let Some(time) = self.usage.next {
            tx.wake_after(time.saturating_duration_since(now));
        }
        due
    }
}

impl Model {
    fn prepare_spend(&mut self, tx: &mut Tx, now: Instant) {
        if self.usage.spend.is_none() && self.bridge.connected() && self.keeps_usage_ready() {
            self.usage.sync_spend(&self.bridge, tx, now);
        }
    }
}

impl Panel {
    fn sync_spend(
        &mut self,
        bridge: &crate::runtime::bridge::Bridge,
        tx: &mut Tx,
        now: Instant,
    ) -> bool {
        if matches!(self.request, Load::Pending(_)) {
            return false;
        }
        if let Some(deadline) = self.expires.filter(|time| *time > now) {
            tx.wake_after(deadline - now);
            return false;
        }
        self.request = bridge.load_spend();
        if matches!(self.request, Load::Failed(_)) {
            self.expires = Some(now + MINUTE);
            tx.wake_after(MINUTE);
            return true;
        }
        self.finish_request(tx, now)
    }

    fn finish_request(&mut self, tx: &mut Tx, now: Instant) -> bool {
        if !self.request.poll(tx) {
            return false;
        }
        if let Load::Ready(rows) = &mut self.request {
            if self.tab != Tab::Limits
                && self
                    .provider
                    .is_some_and(|p| !rows.iter().any(|r| r.source == p))
            {
                self.provider = None;
            }
            self.spend = Some(std::mem::take(rows));
            self.request = Load::Idle;
            self.breakdown.take();
        }
        self.expires = Some(now + MINUTE);
        tx.wake_after(MINUTE);
        true
    }
}

fn remaining(left: Duration) -> String {
    let minutes = left.as_secs() / 60;
    match minutes {
        0 => "<1m".into(),
        1..60 => format!("{minutes}m"),
        60..1440 => format!("{}h {}m", minutes / 60, minutes % 60),
        _ => format!("{}d {}h", minutes / 1440, minutes / 60 % 24),
    }
}

fn tone(window: &UsageWindow, warn: WarnPercent) -> u32 {
    if window.limited || window.used >= 100 {
        crate::ui::widgets::RED
    } else if warn.reached_by(window.used) {
        WAITING
    } else {
        ONLINE
    }
}

fn span(span: &WindowSpan) -> String {
    match span {
        WindowSpan::FiveHours => "5 hours".into(),
        WindowSpan::Weekly => "Weekly".into(),
        WindowSpan::Monthly => "Monthly".into(),
        WindowSpan::Rolling => "Rolling".into(),
        WindowSpan::Lasting(left) => remaining(*left),
        WindowSpan::Named(name) => name.clone(),
    }
}

fn status(entry: Option<&UsageShown>) -> &str {
    if let Some(note) = entry.and_then(|e| e.note.as_ref()) {
        return match note {
            UsageNote::Starting => "Starting…",
            UsageNote::HostNotReady => "Host unavailable",
            UsageNote::Broken(_) => "Unavailable",
        };
    }
    match entry.and_then(|e| e.reading.as_ref()?.failure()) {
        Some(UsageFailure::SignedOut) => "Signed out",
        Some(UsageFailure::RateLimited { .. }) => "Rate limited",
        Some(UsageFailure::NoSubscription) => "No plan",
        Some(UsageFailure::Unreachable | UsageFailure::Unrecognised) => "Unavailable",
        None => "Reading…",
    }
}

fn label(value: &str, tint: u32) -> El {
    text(value.to_owned())
        .font(TextStyle::new(12., 500.))
        .color(color(tint))
}

pub(super) fn view(m: &Model, (w, h): (f32, f32)) -> El {
    let width = (w - 40.).clamp(0., 980.);
    let height = (h * 0.88).min(760.);
    let mut panel = col()
        .key("usage-panel")
        .role("dialog")
        .label(TITLE)
        .size(width, height)
        .radius(16.)
        .fill(color(ui::SURFACE))
        .border(1., crate::ui::theme::wash().alpha(0.14))
        .modal(true, |s: &mut State| s.home.menu = Menu::Closed)
        .child(controls::header(m, width))
        .child(el().h(1.).fill(crate::ui::theme::wash().alpha(0.1)))
        .child(report::body(m, width));
    if let Some(filter) = m.usage.chooser {
        panel = panel.child(controls::choices(m, filter));
    }
    el().key("usage-overlay")
        .absolute(0., 0.)
        .size(w, h)
        .center()
        .fill(rune::Color::BLACK.alpha(0.62))
        .child(panel)
}
#[cfg(test)]
mod tests;
