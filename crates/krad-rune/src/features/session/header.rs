pub(crate) mod panes;
pub(crate) mod tools;
use super::{FONT_SIZE, GAP};
use crate::{
    runtime::profile::{Group, Session},
    ui,
    ui::tokens::{button, ink, label, mono, DIM, FG, SOFT},
    ui::widgets::{font, BODY},
    Page, State,
};
use rune::{col, el, row, Color, El, LoopSpec, Shadow, Tx};

const HEIGHT: f32 = 52.;
const BADGE: f32 = 18.;
const BADGE_COLOR: u32 = 0x3a_3a3a;
const SEPARATOR: u32 = 0x5c_5c5c;
const TITLE_SIZE: f32 = 14.;
const TITLE_WEIGHT: f32 = 500.;
const OVERFLOW_SIZE: f32 = 28.;
const OVERFLOW_RADIUS: f32 = 6.;
const HOVER: f32 = 0.06;
const MENU_WIDTH: f32 = 200.;
const MENU_RADIUS: f32 = 8.;
const MENU_PADDING: f32 = 4.;
const MENU_ITEM_HEIGHT: f32 = 30.;
const MENU_FILL: u32 = 0x1c_1c1c;
const MENU_BORDER: f32 = 0.1;
const MENU_SHADOW_Y: f32 = 16.;
const MENU_SHADOW_BLUR: f32 = 48.;
const MENU_SHADOW_SPREAD: f32 = -6.;
const MENU_SHADOW_ALPHA: f32 = 0.6;
const MENU_OFFSET: f32 = 4.;
const RING_SIZE: f32 = 14.;
const RING_STROKE: f32 = 1.5;
const RING_SPIN: f64 = 0.8;
const READOUT_SIZE: f32 = 13.;
const READOUT_GAP: f32 = 8.;
const THOUSAND: u64 = 1_000;
const MILLION: u64 = 1_000_000;
const CENTS: u64 = 100;
pub(super) const BACK: &str = "Back to sessions";
pub(super) const LIVE: &str = "Live";
pub(super) const OVERFLOW: &str = "session-overflow";
pub(super) const MENU: &str = "session-menu";
pub(super) const ACTIVITY: &str = "session-activity";
pub(super) const READOUT: &str = "session-readout";
pub(super) const STATUS: &str = "session-status";
const OVERFLOW_LABEL: &str = "Session actions";

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Metrics {
    pub(crate) working: bool,
    pub(crate) tokens: Option<u64>,
    pub(crate) window: Option<u64>,
    pub(crate) cost_cents: Option<u64>,
}

impl Metrics {
    pub(super) fn shown(self) -> bool {
        self.working || self.tokens.is_some() || self.cost_cents.is_some()
    }
    fn readout(self) -> Option<String> {
        let parts: Vec<String> = self
            .tokens
            .map(tokens)
            .into_iter()
            .chain(self.cost_cents.map(cost))
            .collect();
        (!parts.is_empty()).then(|| parts.join(" · "))
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Overflow {
    pub(crate) split: Option<fn(&mut crate::shell::Model)>,
    pub(crate) review: bool,
    pub(crate) rename: Option<fn(&mut crate::shell::Model, &mut Tx)>,
    pub(crate) open: bool,
    pub(crate) toggle: fn(&mut State),
    pub(crate) new_session: Option<fn(&mut State, &mut Tx)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Open(Page),
    NewSession,
}

const ACTIONS: [(&str, &str, &str, Action); 4] = [
    (
        "session-menu-editor",
        "Editor",
        "⌘E",
        Action::Open(Page::Editor),
    ),
    (
        "session-menu-variants",
        "Variants",
        "",
        Action::Open(Page::Variants),
    ),
    (
        "session-menu-settings",
        "Settings",
        crate::features::palette::settings_hint(rune::KeyPlatform::current()),
        Action::Open(Page::Settings),
    ),
    ("session-menu-new", "New session", "⌘N", Action::NewSession),
];

pub(super) fn tokens(count: u64) -> String {
    let scaled = |unit: u64, suffix: char| {
        let tenths = count / (unit / 10);
        match tenths % 10 {
            0 => format!("{}{suffix}", tenths / 10),
            rest => format!("{}.{rest}{suffix}", tenths / 10),
        }
    };
    if count >= MILLION {
        scaled(MILLION, 'M')
    } else if count >= THOUSAND {
        scaled(THOUSAND, 'k')
    } else {
        count.to_string()
    }
}

pub(super) fn cost(cents: u64) -> String {
    format!("${}.{:02}", cents / CENTS, cents % CENTS)
}

pub(super) fn badge(value: &str) -> El {
    let initial = value
        .trim()
        .chars()
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().collect());
    el().size(BADGE, BADGE)
        .radius(4.)
        .center()
        .fill(ink(BADGE_COLOR))
        .child(label(initial, 11., BODY).font(font(11., 600.)))
}

fn ring(running: bool) -> El {
    let base = el()
        .key(ACTIVITY)
        .size(RING_SIZE, RING_SIZE)
        .radius(RING_SIZE / 2.)
        .border(RING_STROKE, ink(BADGE_COLOR));
    if !running {
        return base;
    }
    base.child(
        el().size(RING_SIZE / 2., RING_STROKE)
            .absolute(RING_SIZE / 4., 0.)
            .fill(ink(SOFT)),
    )
    .looping(LoopSpec::rotation(RING_SPIN))
}

fn item(key: &'static str, name: &'static str, hint: &'static str) -> El {
    row()
        .key(key)
        .label(name)
        .role("menuitem")
        .focusable(true)
        .h(MENU_ITEM_HEIGHT)
        .px(GAP)
        .gap(GAP)
        .radius(OVERFLOW_RADIUS)
        .center_y()
        .hover_fill(crate::ui::theme::wash().alpha(HOVER))
        .child(label(name, FONT_SIZE, FG).grow(1.).min_w(0.).truncate())
        .child(mono(hint, 12., DIM))
}

pub(super) fn menu(overflow: Overflow) -> El {
    let toggle = overflow.toggle;
    let mut list = col()
        .key(MENU)
        .role("menu")
        .w(MENU_WIDTH)
        .padding(MENU_PADDING)
        .radius(MENU_RADIUS)
        .fill(ink(MENU_FILL))
        .border(1., crate::ui::theme::wash().alpha(MENU_BORDER))
        .box_shadow(Shadow {
            y: MENU_SHADOW_Y,
            blur: MENU_SHADOW_BLUR,
            spread: MENU_SHADOW_SPREAD,
            color: Color::BLACK.alpha(MENU_SHADOW_ALPHA),
            ..Shadow::default()
        })
        .anchored_fit(
            OVERFLOW,
            rune::Side::Bottom,
            rune::Align::Start,
            MENU_OFFSET,
        );
    if let Some(rename) = overflow.rename {
        list = list.child(
            item("session-menu-rename", "Rename session", "")
                .on_press(move |s: &mut State, tx: &mut Tx| rename(&mut s.home, tx)),
        );
    }
    if overflow.rename.is_some() {
        for (key, label, mode) in [
            (
                "session-menu-archive",
                "Archive session",
                krad_runtime::CloseMode::Archive,
            ),
            (
                "session-menu-delete",
                "Delete session…",
                krad_runtime::CloseMode::Delete,
            ),
        ] {
            list =
                list.child(item(key, label, "").press_on_return().on_press(
                    move |s: &mut State, tx: &mut Tx| s.home.ask_close_item(None, mode, tx),
                ));
        }
        list = list.child(
            item("session-menu-history", "Project archive", "")
                .press_on_return()
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    toggle(s);
                    s.home.open_archive(tx);
                }),
        );
    }
    if let Some(split) = overflow.split {
        list = list.child(
            item("session-menu-split", "Split terminal", "")
                .on_press(move |s: &mut State| split(&mut s.home)),
        );
    }
    if overflow.review {
        list = list.child(
            item("session-menu-changes", super::REVIEW_CHANGES, "").on_press(
                move |s: &mut State, tx: &mut Tx| {
                    toggle(s);
                    s.home.review_changes(tx);
                },
            ),
        );
    }
    for (key, name, hint, action) in ACTIONS {
        let entry = item(key, name, hint);
        let entry = match (action, overflow.new_session) {
            (Action::Open(page), _) => entry.on_press(move |s: &mut State| {
                toggle(s);
                s.navigate(page);
            }),
            (Action::NewSession, Some(start)) => {
                entry.on_press(move |s: &mut State, tx: &mut Tx| {
                    toggle(s);
                    start(s, tx);
                })
            }
            (Action::NewSession, None) => continue,
        };
        list = list.child(entry);
    }
    list
}

fn overflow_button(overflow: Overflow) -> El {
    let toggle = overflow.toggle;
    let trigger = row()
        .key(OVERFLOW)
        .label(OVERFLOW_LABEL)
        .role("button")
        .focusable(true)
        .checked(overflow.open)
        .size(OVERFLOW_SIZE, OVERFLOW_SIZE)
        .radius(OVERFLOW_RADIUS)
        .center()
        .hover_fill(crate::ui::theme::wash().alpha(HOVER))
        .child(label("···", TITLE_SIZE, DIM))
        .on_press(move |s: &mut State| toggle(s));
    el().size(OVERFLOW_SIZE, OVERFLOW_SIZE).child(trigger)
}

fn readout(metrics: Metrics) -> Option<El> {
    if !metrics.shown() {
        return None;
    }
    let mut readout = row()
        .key(READOUT)
        .gap(READOUT_GAP)
        .child(if metrics.working {
            ring(true)
        } else {
            super::context::ratio(metrics).map_or_else(
                || ring(false),
                |share| {
                    crate::ui::charts::ring(&[(share, super::context::tint(share))], RING_SIZE)
                        .key(ACTIVITY)
                },
            )
        });
    if let Some(value) = metrics.readout() {
        readout = readout.child(mono(value, READOUT_SIZE, SOFT));
    }
    Some(super::context::trigger(readout, metrics))
}

pub(super) fn view_rich(
    group: &Group,
    session: &Session,
    status: &str,
    metrics: Metrics,
    docked: bool,
    overflow: Option<Overflow>,
) -> El {
    let mut bar = row()
        .pl(if docked { 16. } else { 8. })
        .pr(12.)
        .gap(GAP)
        .h(HEIGHT)
        .center_y();
    if !docked {
        bar = bar.child(
            button(BACK)
                .px(6.)
                .child(label("‹", 18., SOFT))
                .on_press(|s: &mut State| s.home.back_to_sessions()),
        );
    }
    bar = bar
        .child(badge(&group.name).key("session-badge"))
        .child(
            label(&group.name, TITLE_SIZE, DIM)
                .key("session-group")
                .shrink()
                .min_w(0.)
                .truncate_fade(),
        )
        .child(label("/", TITLE_SIZE, SEPARATOR).key("session-slash"))
        .child(
            label(
                session.placement.as_ref().map_or_else(
                    || session.title.clone(),
                    |cloud| format!("{} · Cloud · {}", session.title, cloud.branch),
                ),
                TITLE_SIZE,
                FG,
            )
            .key("session-title")
            .font(font(TITLE_SIZE, TITLE_WEIGHT))
            .min_w(0.)
            .shrink()
            .truncate_fade(),
        );
    if let Some(overflow) = overflow {
        bar = bar.child(overflow_button(overflow).key("session-overflow-slot"));
    }
    bar = bar.child(el().key("session-spacer").grow(1.));
    if let Some(readout) = readout(metrics) {
        bar = bar.child(readout);
    }
    if session.waiting {
        bar = bar.child(ui::dot(ui::WAITING).key("session-waiting"));
    }
    if status == LIVE {
        return bar;
    }
    bar.child(
        label(status, FONT_SIZE, DIM)
            .key(STATUS)
            .shrink()
            .min_w(0.)
            .truncate_fade(),
    )
}

#[cfg(test)]
pub(crate) mod tests;
