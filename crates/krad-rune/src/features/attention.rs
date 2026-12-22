mod card;
#[cfg(test)]
mod tests;
use crate::{
    runtime::attention_feed::format_location,
    runtime::profile::Profile,
    ui::widgets::{
        c, clipped_panel as panel, dot, hair, heading, label, mono, selection, space, strip,
        ACTIVE, GOLD, MUTED, SUB, WHITE,
    },
    State,
};
use card::{card, front_ask};
#[cfg(test)]
use krad_domain::AskAnswer;
#[cfg(test)]
use krad_domain::AskKind;
use krad_domain::AttentionKind;
#[cfg(test)]
use krad_domain::PickedAnswer;
use krad_protocol::{AttentionNotice, ChatAsk, ChatCommand};
use rune::{col, row, El, ScrollSpec};
use std::time::SystemTime;

const WIDTH: f32 = 440.;
#[cfg(test)]
const BAR: f32 = 44.;
#[cfg(test)]
const GUTTER: f32 = 8.;
const HEADER_HEIGHT: f32 = 52.;
const CLOSE_SIZE: f32 = 28.;
const ACTION_HEIGHT: f32 = 28.;
const ACTION_PADDING: f32 = 10.;
const TAB_GAP: f32 = 2.;
const TAB_HEIGHT: f32 = 28.;
const TAB_PADDING: f32 = 12.;
const MAX_TAB_WIDTH: f32 = 80.;
const MAX_INLINE_OPTIONS: usize = 3;
const CARD_RADIUS: f32 = 10.;
const HISTORY_ROW_HEIGHT: f32 = 30.;
const BLUE: u32 = 0xa2_bc_ff;
const FIRST: u32 = 0x1f_1f1f;
const CARD_FILL: u32 = 0x1c_1c1c;
const FILTERS: [(&str, Option<AttentionKind>); 5] = [
    ("All", None),
    ("Allow", Some(AttentionKind::Permission)),
    ("Asks", Some(AttentionKind::Ask)),
    ("Errors", Some(AttentionKind::Error)),
    ("Finished", Some(AttentionKind::Finished)),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AttentionAction {
    ToggleQuietHours,
    OpenReview,
    RetryNotice(AttentionNotice),
    MarkSeen(AttentionNotice),
    Answer(ChatCommand),
    Close,
}

#[derive(Default)]
pub(crate) struct Model {
    filter: Option<AttentionKind>,
    pub(crate) pending_action: Option<AttentionAction>,
}

impl Model {
    pub(crate) fn take_action(&mut self) -> Option<AttentionAction> {
        self.pending_action.take()
    }
}

pub(crate) fn ago(now: SystemTime, at: SystemTime) -> String {
    let seconds = now.duration_since(at).unwrap_or_default().as_secs();
    match seconds {
        0 => "now".into(),
        1..60 => format!("{seconds}s"),
        60..3600 => format!("{}m", seconds / 60),
        3600..86400 => format!("{}h", seconds / 3600),
        _ => format!("{}d", seconds / 86400),
    }
}

fn ghost_button(title: &str) -> El {
    row()
        .center()
        .radius(6.)
        .h(ACTION_HEIGHT)
        .px(ACTION_PADDING)
        .label(title)
        .role("button")
        .focusable(true)
        .hover_fill(hair())
        .child(label(title, 13., SUB))
}

fn submit_answer(s: &mut State, command: ChatCommand) {
    if !s.home.answer_notice(command.clone()) {
        s.home.inbox.pending_action = Some(AttentionAction::Answer(command));
    }
}

#[derive(Default, Clone, Copy)]
pub(crate) struct QuietHours {
    pub(crate) enabled: bool,
    pub(crate) blocked: Option<&'static str>,
}

fn header(count: usize, quiet_hours: QuietHours) -> El {
    let mut quiet = row()
        .key("Quiet hours")
        .label("Quiet hours")
        .role("switch")
        .checked(quiet_hours.enabled)
        .disabled(quiet_hours.blocked.is_some())
        .focusable(quiet_hours.blocked.is_none())
        .center_y()
        .gap(6.)
        .h(ACTION_HEIGHT)
        .px(8.)
        .radius(6.)
        .hover_fill(hair())
        .on_press(|s: &mut State| {
            s.home.inbox.pending_action = Some(AttentionAction::ToggleQuietHours);
        });
    if quiet_hours.enabled {
        quiet = quiet
            .fill(c(ACTIVE))
            .child(dot(GOLD))
            .child(label("Quiet hours", 13., WHITE));
    } else {
        quiet = quiet.child(label("Quiet hours", 13., SUB));
    }
    strip(10.)
        .h(HEADER_HEIGHT)
        .pl(16.)
        .pr(12.)
        .child(heading("Attention", 14.))
        .child(mono(&count.to_string(), 12., MUTED))
        .child(space())
        .child(quiet)
        .child(
            row()
                .key("Close inbox")
                .focusable(true)
                .label("Close inbox")
                .role("button")
                .size(CLOSE_SIZE, CLOSE_SIZE)
                .center()
                .radius(6.)
                .hover_fill(hair())
                .on_press(|s: &mut State| {
                    s.home.inbox.pending_action = Some(AttentionAction::Close);
                    s.home.dismiss_attention();
                })
                .child(crate::ui::tokens::close_icon(16., SUB)),
        )
}

fn filters(m: &Model, width: f32) -> El {
    let tab_width = ((width - 2. * TAB_PADDING - 4. * TAB_GAP) / 5.).clamp(0., MAX_TAB_WIDTH);
    let index = FILTERS
        .iter()
        .position(|(_, kind)| *kind == m.filter)
        .unwrap_or_default();
    let mut list = row().px(TAB_PADDING).pb(10.).gap(TAB_GAP).child(selection(
        "inbox-filter",
        index,
        [TAB_PADDING, 0.],
        [tab_width + TAB_GAP, 0.],
        [tab_width, TAB_HEIGHT],
    ));
    for (name, kind) in FILTERS {
        let color = if kind == m.filter { WHITE } else { SUB };
        list = list.child(
            row()
                .key(format!("inbox-{name}"))
                .label(name)
                .role("button")
                .focusable(true)
                .press_on_return()
                .size(tab_width, TAB_HEIGHT)
                .radius(6.)
                .center()
                .hover_fill(hair())
                .child(label(name, 13., color))
                .on_press(move |s: &mut State| s.home.inbox.filter = kind),
        );
    }
    list
}

fn history_section(history: &[AttentionNotice], now: SystemTime, profile: Option<&Profile>) -> El {
    let mut section = col()
        .key("earlier-today")
        .child(label("Earlier today", 12., MUTED).ml(12.).mt(16.).mb(6.));
    for (index, item) in history.iter().enumerate() {
        let first_line = item.title.lines().next().map_or("", str::trim);
        let (kind, color) = card::badge(item.kind);
        let location = format_location(item, profile);
        let summary = if first_line.is_empty() {
            &location
        } else {
            first_line
        };
        section = section.child(
            strip(10.)
                .key(format!("history-{index}"))
                .h(HISTORY_ROW_HEIGHT)
                .px(12.)
                .help(location.clone())
                .child(dot(color))
                .child(label(kind, 12., MUTED))
                .child(
                    label(summary, 13., SUB)
                        .grow(1.)
                        .min_w(0.)
                        .shrink()
                        .truncate_fade(),
                )
                .child(mono(&ago(now, item.at.into()), 12., MUTED)),
        );
    }
    section
}

pub(crate) fn docked_view(
    m: &Model,
    notices: &[AttentionNotice],
    history: &[AttentionNotice],
    asks: &[ChatAsk],
    profile: Option<&Profile>,
    quiet_hours: QuietHours,
    width: f32,
) -> El {
    let panel_width = width.clamp(0., WIDTH);
    let mut feed = col()
        .key("inbox-feed")
        .grow(1.)
        .min_h(0.)
        .px(8.)
        .pb(8.)
        .scroll(ScrollSpec::default());
    if let Some(reason) = quiet_hours.blocked {
        feed = feed.child(
            row()
                .key("quiet-hours-status")
                .px(8.)
                .py(6.)
                .child(label(reason, 12., MUTED)),
        );
    }
    let now = SystemTime::now();
    let mut count = 0;
    for notice in notices {
        if m.filter.is_some_and(|kind| notice.kind != kind) {
            continue;
        }
        feed = feed.child(card(
            notice,
            now,
            count == 0,
            front_ask(notice, asks),
            profile,
        ));
        count += 1;
    }
    if notices.is_empty() {
        feed = feed.child(row().key("empty-inbox").center().py(40.).child(label(
            "Nothing is waiting for you.",
            14.,
            MUTED,
        )));
    } else if count == 0 {
        feed = feed.child(
            col()
                .key("inbox-no-matches")
                .center()
                .py(32.)
                .gap(8.)
                .child(label("No matches for this filter.", 14., MUTED))
                .child(
                    ghost_button("Show all")
                        .key("inbox-clear-filter")
                        .press_on_return()
                        .on_press(|s: &mut State, tx: &mut rune::Tx| {
                            s.home.inbox.filter = None;
                            tx.focus("inbox-All", true);
                        }),
                ),
        );
    }
    if !history.is_empty() {
        feed = feed.child(history_section(history, now, profile));
    }
    panel()
        .key("live-attention")
        .w(panel_width)
        .h_full()
        .hit()
        .frame_motion(crate::ui::motion::GLIDE)
        .child(
            col()
                .w(panel_width)
                .h_full()
                .child(header(notices.len(), quiet_hours))
                .child(filters(m, panel_width))
                .child(feed),
        )
}

#[cfg(test)]
pub(crate) fn view(
    m: &Model,
    notices: &[AttentionNotice],
    width: f32,
    height: f32,
    asks: &[ChatAsk],
) -> El {
    let panel_width = (width - 2. * GUTTER).clamp(0., WIDTH);
    let available = (height - BAR - GUTTER).max(0.);
    rune::el()
        .key("attention-overlay")
        .absolute((width - panel_width - GUTTER).max(0.), BAR)
        .size(panel_width, available)
        .child(docked_view(
            m,
            notices,
            &[],
            asks,
            None,
            QuietHours::default(),
            panel_width,
        ))
}
