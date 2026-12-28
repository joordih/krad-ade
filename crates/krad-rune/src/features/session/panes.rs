use super::{empty, label, panel, side::Placement, title, Frame, Model, Session, BODY, DIM, GAP};
use crate::{
    features::chat as chat_view, runtime::bridge::Bridge, runtime::profile::Pane, ui::motion, State,
};
use krad_domain::{snap_share, DividerId, MIN_PANE_SHARE};
use krad_domain::{Axis, EnvironmentName, NodeKind, PaneId, PaneNode, TerminalId};
use krad_protocol::AgentRef;
use rune::{col, el, row, Cursor, Drag, El, Phase, ScrollSpec, Tx};

const MIN_WIDTH: f32 = 384.;
const MIN_HEIGHT: f32 = 300.;
const TITLE_HEIGHT: f32 = 44.;
const TITLE_INSET: f32 = 18.;

impl Model {
    pub(crate) fn fits_layout(
        &self,
        session: &Session,
        root: &PaneNode,
        available: f32,
        height: f32,
    ) -> bool {
        let width = chat_width(available, self.placement(available, session));
        fits(root, width, height)
    }
}

fn chat_width(room: f32, placement: Option<Placement>) -> f32 {
    match placement {
        Some(Placement::Beside(span)) => room - span.width - GAP,
        Some(Placement::Cover(_)) => 0.,
        _ => room,
    }
}

fn fits(root: &PaneNode, width: f32, height: f32) -> bool {
    width >= minimum(root, Axis::Row) && height >= minimum(root, Axis::Column)
}

fn titled(key: String, pane: &Pane, body: El) -> El {
    let title = row()
        .h(TITLE_HEIGHT)
        .items_center()
        .px(TITLE_INSET)
        .child(label(title(pane), 14., BODY).truncate());
    panel()
        .key(key)
        .grow(1.)
        .min_w(0.)
        .w(0.)
        .child(title)
        .child(body)
}

pub(super) fn arrange(
    model: &Model,
    session: &Session,
    content: El,
    frame: &Frame<'_>,
    room: f32,
    placement: Option<Placement>,
) -> El {
    let (Some(layout), Some((home, env, height)), Some(index)) =
        (&session.layout, frame.neighbors, model.active(session))
    else {
        return content;
    };
    let active = &session.panes[index];
    let Some(focus) = layout.pane_of(active.id) else {
        return content;
    };
    let width = chat_width(room, placement);
    let rectangles = layout.layout();
    if !matches!(
        active.kind,
        NodeKind::Chat | NodeKind::Terminal | NodeKind::Extension
    ) || active.cloud
        || rectangles.len() < 2
        || !fits(&layout.root, width, height)
    {
        return content;
    }
    let mut leaves = Vec::new();
    for (id, _) in rectangles {
        if id == focus {
            continue;
        }
        let Some(group) = layout.pane(id) else {
            return content;
        };
        let shown = group
            .shown
            .into_iter()
            .chain(group.tabs.iter().copied())
            .filter(|tab| group.tabs.contains(tab) && !model.hidden.contains(tab))
            .find_map(|tab| session.panes.iter().enumerate().find(|(_, p)| p.id == tab));
        let Some((at, pane)) = shown.filter(|(_, p)| !p.cloud && p.id != active.id) else {
            return content;
        };
        let view = match pane.kind {
            NodeKind::Chat => neighbor(&home.bridge, env, at, pane),
            NodeKind::Extension => {
                let Some(shown) = frame.extension else {
                    return content;
                };
                titled(
                    format!("extension-pane-{}", pane.id.0),
                    pane,
                    shown(pane.id),
                )
            }
            NodeKind::Terminal
                if model.shell(session) == Some(at)
                    && !(model.terminal_tab()
                        && matches!(placement, Some(Placement::Beside(_)))) =>
            {
                let shell = super::terminal::view(&model.terminal, Some(pane));
                titled(
                    format!("shell-pane-{}", pane.id.0),
                    pane,
                    shell.key("terminal-content"),
                )
            }
            _ => return content,
        };
        leaves.push((id, view));
    }
    leaves.push((focus, content));
    compose(
        &layout.root,
        &mut leaves,
        [width, height],
        model.pane_preview,
        home.can_edit_panes(),
    )
    .w(0.)
    .grow(1.)
    .min_w(0.)
    .h_full()
}

fn compose(
    node: &PaneNode,
    leaves: &mut Vec<(PaneId, El)>,
    size: [f32; 2],
    preview: Option<(DividerId, f32)>,
    editable: bool,
) -> El {
    match node {
        PaneNode::Pane(id) => leaves
            .iter()
            .position(|(key, _)| key == id)
            .map_or_else(rune::el, |at| leaves.swap_remove(at).1),
        PaneNode::Split {
            divider,
            axis,
            ratio,
            first,
            second,
        } => {
            let horizontal = *axis == Axis::Row;
            let at = usize::from(!horizontal);
            let span = size[at] - GAP;
            let ratio = preview
                .filter(|(id, _)| id == divider)
                .map_or(*ratio, |(_, value)| value);
            let mut a = size;
            let mut b = size;
            a[at] = span * ratio;
            b[at] = span * (1. - ratio);
            let grip = Grip {
                id: *divider,
                horizontal,
                span,
                ratio,
                min: (minimum(first, *axis) / span)
                    .max(MIN_PANE_SHARE)
                    .min(ratio),
                max: (1. - minimum(second, *axis) / span)
                    .min(1. - MIN_PANE_SHARE)
                    .max(ratio),
            };
            let wrap = |child: El, share: f32| {
                let cell = row().min_w(0.).min_h(0.).grow(share * 100.);
                let cell = if horizontal {
                    cell.w(0.).h_full()
                } else {
                    cell.h(0.).w_full()
                };
                cell.child(child)
            };
            let pair = if horizontal { row() } else { col() };
            pair.key(format!("session-pair-{}", divider.0))
                .w_full()
                .h_full()
                .child(wrap(compose(first, leaves, a, preview, editable), ratio))
                .child(grip.view(editable))
                .child(wrap(
                    compose(second, leaves, b, preview, editable),
                    1. - ratio,
                ))
        }
    }
}

fn neighbor(bridge: &Bridge, env: &str, index: usize, pane: &Pane) -> El {
    let key = AgentRef {
        environment: EnvironmentName::new(env.to_owned()),
        terminal: pane.id,
    };
    let mounted = key.clone();
    let source = pane.transcript.clone();
    let id = pane.id;
    let body = match bridge.neighbor(&key) {
        Ok(messages) if messages.len() > 0 => history(id, messages),
        Ok(_) => empty("No messages yet"),
        Err(status) => empty(status),
    };
    panel()
        .key(format!("neighbor-{}-{}", env, id.0))
        .grow(1.)
        .min_w(0.)
        .w(0.)
        .px(12.)
        .py(8.)
        .on_mount(move |s: &mut State, tx: &mut Tx| {
            s.home
                .bridge
                .mount_neighbor(mounted.clone(), source.clone(), tx);
        })
        .on_unmount(move |s: &mut State, _: &mut Tx| s.home.bridge.unmount_neighbor(&key))
        .child(
            row()
                .h(36.)
                .items_center()
                .px(8.)
                .child(label(title(pane), 14., BODY).grow(1.).min_w(0.).truncate()),
        )
        .child(body)
        .child(
            row()
                .key(format!("focus-chat-{}", id.0))
                .role("button")
                .label(format!("Focus {}", title(pane)))
                .focusable(true)
                .press_on_return()
                .items_center()
                .h(44.)
                .px(12.)
                .radius(8.)
                .fill(crate::ui::theme::wash().alpha(0.06))
                .hover_fill(crate::ui::theme::wash().alpha(0.12))
                .child(label("Continue in this chat", 13., DIM))
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    s.home.detail.select_pane(index);
                    tx.focus(chat_view::DRAFT, false);
                }),
        )
}

fn history(id: TerminalId, messages: chat_view::Messages) -> El {
    let count = messages.len();
    col()
        .key(format!("neighbor-messages-{}", id.0))
        .grow(1.)
        .min_h(0.)
        .scroll(ScrollSpec::stick_bottom())
        .child(
            col()
                .w_full()
                .growth(motion::ANSWERS)
                .virtual_rows_version(count)
                .virtual_rows(
                    count,
                    72.,
                    move |_: &State, i| format!("neighbor-{}-{i}", id.0).into(),
                    move |s: &State, i| {
                        let row = col()
                            .w_full()
                            .px(10.)
                            .py(8.)
                            .child(chat_view::adjacent_message(
                                &s.home.chat,
                                id.0,
                                &messages,
                                i,
                            ));
                        motion::writing(row, messages.is_written_at(i), 0.)
                    },
                ),
        )
}

fn minimum(node: &PaneNode, direction: Axis) -> f32 {
    match node {
        PaneNode::Pane(_) => {
            if direction == Axis::Row {
                MIN_WIDTH
            } else {
                MIN_HEIGHT
            }
        }
        PaneNode::Split {
            axis,
            first,
            second,
            ratio,
            ..
        } => {
            let a = minimum(first, direction);
            let b = minimum(second, direction);
            if *axis == direction {
                (a / ratio).max(b / (1. - ratio)) + GAP
            } else {
                a.max(b)
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Grip {
    id: DividerId,
    horizontal: bool,
    span: f32,
    ratio: f32,
    min: f32,
    max: f32,
}

impl Grip {
    fn bounded(self, ratio: f32) -> f32 {
        let snapped = snap_share(ratio.clamp(self.min, self.max));
        if (self.min..=self.max).contains(&snapped) {
            snapped
        } else {
            self.ratio
        }
    }

    fn view(self, editable: bool) -> El {
        let grip = if self.horizontal {
            el().w(GAP).h_full()
        } else {
            el().h(GAP).w_full()
        };
        if !editable {
            return grip;
        }
        let id = self.id;
        grip.cursor(if self.horizontal {
            Cursor::ResizeColumn
        } else {
            Cursor::ResizeRow
        })
        .key(format!("chat-divider-{}", id.0))
        .role("separator")
        .label("Resize panes")
        .hover_fill(crate::ui::theme::wash().alpha(0.1))
        .radius(4.)
        .range_value(
            f64::from(self.ratio),
            f64::from(self.min),
            f64::from(self.max),
        )
        .range_step(0.05)
        .on_step(move |s: &mut State, delta, _| {
            let change = f32::from(i16::try_from(delta).unwrap_or_default()) * 0.05;
            s.home.resize_chats(id, self.bounded(self.ratio + change));
        })
        .on_drag(move |s: &mut State, d: &mut Drag, _| {
            if d.phase == Phase::Down {
                d.data = self.ratio;
                return;
            }
            if d.cancelled() {
                s.home.detail.pane_preview = None;
                return;
            }
            let delta = if self.horizontal { d.dx } else { d.dy };
            let ratio = self.bounded(d.data + delta / self.span);
            s.home.detail.pane_preview = Some((id, ratio));
            if d.phase == Phase::Up {
                s.home.resize_chats(id, ratio);
                if s.home.can_edit_panes() {
                    s.home.detail.pane_preview = None;
                }
            }
        })
    }
}
