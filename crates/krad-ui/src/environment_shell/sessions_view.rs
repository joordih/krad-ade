use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    div, px, rgb, AnyElement, Context, FontWeight, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, SharedString, StatefulInteractiveElement, Styled,
};
use krad_domain::{
    AgentPreset, AgentState, EnvironmentView, GroupId, Session, SessionAttention, SessionEdit,
    SessionId, SessionSpec, SidebarDensity, TerminalId,
};

use std::borrow::Cow;
use std::rc::Rc;

use super::cloud::{cloud_marker, CloudBadge};
use super::session_look::session_icon;
use super::spending::spend_caption;
use super::terminal_status::CardStatus;
use super::workers::{LeadEnding, NEEDS_YOU_LABEL};
use super::{EnvironmentShell, LiveEnv};
use crate::components::{agent_status, icon, Button, IconName};
use crate::kraddie_avatar::{kraddie_avatar, KraddieSprite};
use crate::theme::{
    hue_rgb, palette, row_fill, row_shadow, ICON_SM, LINE_SM, LINE_XS, NAV_ROW_H, RADIUS_XS,
    SPACE_1, SPACE_1_5, SPACE_2, TEXT_SM, TEXT_XS,
};

const SESSION_ROW_PREFIX: &str = "session-row";
const SESSION_CLOSE_PREFIX: &str = "close-session-";
const CLOSE_SESSION_TOOLTIP: &str = "Close session; its terminals and chats close with it";
const SESSION_MUTE_PREFIX: &str = "mute-session-";
const MUTE_SESSION_TOOLTIP: &str = "Mute notifications and sounds from this session";
const UNMUTE_SESSION_TOOLTIP: &str = "Notify again about this session";
const TABS_SUFFIX: &str = "tabs";
const SESSION_ROW_GROUP_PREFIX: &str = "session-row-hover-";
const SESSION_ROW_PAD_LEFT: f32 = SPACE_1;
const NORMAL_ROW_H: f32 = 44.0;
const CAPTION_SEPARATOR: &str = " · ";
const KRADDIE_AVATAR_SIDE: f32 = 20.0;

pub(super) fn session_terminals(session: &Session) -> impl Iterator<Item = TerminalId> + '_ {
    session
        .tabs
        .tabs
        .iter()
        .flat_map(|tab| tab.tiles.iter().map(|tile| tile.id))
}

const fn urgency(status: CardStatus) -> u8 {
    match status {
        CardStatus::Agent(AgentState::WaitingForInput) => 5,
        CardStatus::Failed => 4,
        CardStatus::Agent(AgentState::Working) => 3,
        CardStatus::Agent(AgentState::Done) => 2,
        CardStatus::Exited => 1,
        CardStatus::Agent(AgentState::Idle) => 0,
    }
}

fn session_status(statuses: impl IntoIterator<Item = CardStatus>) -> CardStatus {
    statuses
        .into_iter()
        .max_by_key(|status| urgency(*status))
        .unwrap_or(CardStatus::Agent(AgentState::Idle))
}

const fn attention_toggle(attention: SessionAttention) -> (IconName, &'static str) {
    match attention {
        SessionAttention::Notify => (IconName::Bell, MUTE_SESSION_TOOLTIP),
        SessionAttention::Muted => (IconName::BellOff, UNMUTE_SESSION_TOOLTIP),
    }
}

impl EnvironmentShell {
    pub(super) fn session_rows(
        &self,
        group: Option<GroupId>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(live) = self.envs.get(&self.active) else {
            return Vec::new();
        };
        live.data
            .sessions_of(group)
            .filter(|session| !self.kraddie_session_hidden(&self.active, session.id))
            .map(|session| {
                let status = Self::status_of(live, session);
                let row = SessionRow {
                    session,
                    status,
                    kraddie: self.session_kraddie_look(
                        &self.active,
                        session.id,
                        status.agent_state(),
                    ),
                    frame: self.kraddies_frame(),
                    active: live.data.active_session == Some(session.id),
                    harness: Self::harness_of(live, session)
                        .map(|harness| self.runtime.settings.acp.harness_name(harness)),
                    spent: spend_caption(&live.data.session_spend(session)),
                    density: self.runtime.settings.sidebar.density,
                    cloud: session.cloud.as_ref().map(|placement| {
                        let waiting = status == CardStatus::Agent(AgentState::WaitingForInput);
                        self.cloud_badge(placement.runner, waiting, cx)
                    }),
                };
                Self::session_row(&row, cx)
            })
            .collect()
    }

    fn harness_of(live: &LiveEnv, session: &Session) -> Option<AgentPreset> {
        session_terminals(session).find_map(|id| {
            live.data
                .nodes
                .iter()
                .find(|node| node.id == id)
                .and_then(|node| node.harness)
                .filter(|harness| *harness != AgentPreset::Shell)
        })
    }

    fn status_of(live: &LiveEnv, session: &Session) -> CardStatus {
        session_status(session_terminals(session).filter_map(|id| {
            let node = live.data.nodes.iter().find(|node| node.id == id)?;
            Some(CardStatus::of(node.state, live.sessions.get(&id)))
        }))
    }

    fn session_row(row: &SessionRow<'_>, cx: &mut Context<Self>) -> AnyElement {
        let pal = palette(cx);
        let id = row.session.id;
        let raw = id.as_u64();
        let unread = row.status == CardStatus::Agent(AgentState::WaitingForInput);
        let count = session_terminals(row.session).count();
        let look = row.session.look;
        let tone = look.color.map_or(pal.text_muted, |hue| hue_rgb(hue, pal));
        let glyph = look.icon.map_or(IconName::Layers, session_icon);
        let quiet = matches!(
            row.status,
            CardStatus::Agent(AgentState::Idle) | CardStatus::Exited
        );
        let normal = row.density == SidebarDensity::Normal;
        let tabs = format!("{count} {TABS_SUFFIX}");
        let hover_group = SharedString::from(format!("{SESSION_ROW_GROUP_PREFIX}{raw}"));
        let reveal = hover_group.clone();
        div()
            .id((SESSION_ROW_PREFIX, raw))
            .group(hover_group)
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(px(SPACE_1_5))
            .h(px(if normal { NORMAL_ROW_H } else { NAV_ROW_H }))
            .pl(px(SESSION_ROW_PAD_LEFT))
            .pr(px(SPACE_2))
            .rounded(px(RADIUS_XS))
            .cursor_pointer()
            .text_size(px(TEXT_SM))
            .line_height(px(LINE_SM))
            .font_weight(if unread {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(rgb(pal.text_strong))
            .when(row.active, |row| {
                row.bg(row_fill(pal, cx)).shadow(row_shadow(pal, cx))
            })
            .hover(|style| style.bg(pal.bg_hover))
            .on_click(cx.listener(move |this: &mut Self, _, _, cx| {
                this.select_session(id, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this: &mut Self, event: &MouseDownEvent, window, cx| {
                    let at = (event.position.x.as_f32(), event.position.y.as_f32());
                    this.customize_session(id, at, window, cx);
                }),
            )
            .map(|element| match &row.kraddie {
                Some(sprite) => {
                    element.child(kraddie_avatar(sprite, KRADDIE_AVATAR_SIDE, row.frame))
                }
                None => element.child(icon(glyph, ICON_SM, tone)),
            })
            .child(Self::session_title(row, &tabs, cx))
            .children(row.cloud.clone().map(|badge| cloud_marker(raw, badge, cx)))
            .child(Self::session_hover_tools(row, tabs, reveal.clone(), cx))
            .child(Self::session_attention_toggle(row, reveal, cx))
            .when(unread, |element| {
                element.child(
                    div()
                        .flex_none()
                        .text_size(px(TEXT_XS))
                        .line_height(px(LINE_XS))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(rgb(pal.attention_text))
                        .child(NEEDS_YOU_LABEL),
                )
            })
            .when(!quiet, |element| {
                element.child(agent_status(row.status.kind(), ICON_SM, pal))
            })
            .into_any_element()
    }

    fn session_title(row: &SessionRow<'_>, tabs: &str, cx: &mut Context<Self>) -> AnyElement {
        let pal = palette(cx);
        let normal = row.density == SidebarDensity::Normal;
        let caption = row
            .harness
            .as_deref()
            .into_iter()
            .chain([tabs])
            .chain(row.spent.as_deref())
            .collect::<Vec<_>>()
            .join(CAPTION_SEPARATOR);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(div().truncate().child(row.session.name.clone()))
            .when(normal, |text| {
                text.child(
                    div()
                        .truncate()
                        .text_size(px(TEXT_XS))
                        .line_height(px(LINE_XS))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(rgb(pal.text_muted))
                        .child(caption),
                )
            })
            .into_any_element()
    }

    fn session_hover_tools(
        row: &SessionRow<'_>,
        tabs: String,
        reveal: SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pal = palette(cx);
        let id = row.session.id;
        let raw = id.as_u64();
        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(px(SPACE_1_5))
            .invisible()
            .group_hover(reveal, Styled::visible)
            .when(row.density == SidebarDensity::Compact, |element| {
                element.child(
                    div()
                        .text_size(px(TEXT_XS))
                        .line_height(px(LINE_XS))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(rgb(pal.text_muted))
                        .child(tabs),
                )
            })
            .when(row.active, |element| {
                element.child(
                    Button::new(SharedString::from(format!("{SESSION_CLOSE_PREFIX}{raw}")))
                        .icon(IconName::Close)
                        .small()
                        .tooltip(CLOSE_SESSION_TOOLTIP)
                        .on_click(cx.listener(move |this: &mut Self, _, window, cx| {
                            cx.stop_propagation();
                            this.ask_end_lead(LeadEnding::CloseSession(id), window, cx);
                        })),
                )
            })
            .into_any_element()
    }

    fn session_attention_toggle(
        row: &SessionRow<'_>,
        reveal: SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = row.session.id;
        let (glyph, tooltip) = attention_toggle(row.session.attention);
        div()
            .flex_none()
            .when(
                row.session.attention == SessionAttention::Notify,
                |element| element.invisible().group_hover(reveal, Styled::visible),
            )
            .child(
                Button::new(SharedString::from(format!(
                    "{SESSION_MUTE_PREFIX}{}",
                    id.as_u64()
                )))
                .icon(glyph)
                .small()
                .tooltip(tooltip)
                .on_click(cx.listener(move |this: &mut Self, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle_session_attention(id, cx);
                })),
            )
            .into_any_element()
    }

    pub(in crate::environment_shell) fn set_view(
        &mut self,
        view: EnvironmentView,
        cx: &mut Context<Self>,
    ) {
        let env = self.active.clone();
        let view = self.runtime.settings.sidebar.reachable_view(view);
        if let Some(live) = self.envs.get_mut(&env) {
            live.view.view = view;
        }
        cx.notify();
        self.save_view();
    }

    fn with_sessions(&mut self, cx: &mut Context<Self>, edit: SessionEdit) {
        let env = self.active.clone();
        let shown = matches!(edit, SessionEdit::Select { .. } | SessionEdit::Open { .. });
        let edited = self.edit_environment(&env, edit, cx);
        if let Some(live) = self.envs.get_mut(&env) {
            if shown && edited.applied() {
                live.view.view = EnvironmentView::Sessions;
            }
            show_current_session(live);
        }
        cx.notify();
        self.save_view();
    }

    fn select_session(&mut self, id: SessionId, cx: &mut Context<Self>) {
        self.leave_main_overlays();
        self.with_sessions(cx, SessionEdit::Select { session: id });
    }

    pub(super) fn leave_main_overlays(&mut self) {
        self.drop_settings();
        self.leave_hosted_chat();
        let env = self.active.clone();
        let extension = self
            .envs
            .get_mut(&env)
            .and_then(|live| live.extension_sidebar.take());
        if extension.is_some() {
            self.remember_extension_views(&env);
        }
    }

    pub(super) fn new_session(
        &mut self,
        group: Option<GroupId>,
        spec: SessionSpec,
        cx: &mut Context<Self>,
    ) {
        self.leave_main_overlays();
        let env = self.active.clone();
        let Some(session) = self.envs.get(&env).map(|live| live.data.next_session_id()) else {
            return;
        };
        let opened = SessionEdit::Open {
            session,
            group,
            name: spec.name,
            shown: true,
        };
        self.with_sessions(cx, opened);
        self.capture_session_baseline(cx);
    }

    pub(super) fn close_session(&mut self, id: SessionId, cx: &mut Context<Self>) {
        let env = self.active.clone();
        self.archive_session(&env, id, cx);
        let workers = self
            .envs
            .get(&env)
            .map_or_else(Vec::new, |live| live.data.open_workers(id));
        let held: Vec<TerminalId> = self
            .envs
            .get(&env)
            .and_then(|live| live.data.session(id))
            .map_or_default(|session| session_terminals(session).collect());
        for terminal in workers.into_iter().chain(held) {
            self.close_terminal_in(&env, terminal, cx);
        }
        self.with_sessions(cx, SessionEdit::Close { session: id });
    }
}

struct SessionRow<'a> {
    session: &'a Session,
    status: CardStatus,
    kraddie: Option<Rc<KraddieSprite>>,
    frame: u64,
    active: bool,
    harness: Option<Cow<'static, str>>,
    spent: Option<String>,
    density: SidebarDensity,
    cloud: Option<CloudBadge>,
}

pub(super) fn show_current_session(live: &mut LiveEnv) {
    let Some(session) = live.data.current_session() else {
        return;
    };
    let current = session.id;
    live.selected_group = session.group;
    let shown = live
        .focused
        .is_some_and(|focused| live.data.session_of(focused) == Some(current));
    if !shown {
        live.focused = live
            .data
            .tabs()
            .and_then(|tabs| tabs.active_tab())
            .and_then(|tab| tab.tiles.first())
            .map(|tile| tile.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_shows_its_most_pressing_terminal() {
        let idle = CardStatus::Agent(AgentState::Idle);
        let working = CardStatus::Agent(AgentState::Working);
        let waiting = CardStatus::Agent(AgentState::WaitingForInput);
        let done = CardStatus::Agent(AgentState::Done);
        assert_eq!(session_status([idle, working, waiting]), waiting);
        assert_eq!(
            session_status([done, CardStatus::Failed, working]),
            CardStatus::Failed
        );
        assert_eq!(session_status([idle, done]), done);
        assert_eq!(session_status([]), idle);
    }

    #[test]
    fn the_attention_toggle_shows_the_state_the_session_is_in() {
        assert_eq!(
            attention_toggle(SessionAttention::Notify),
            (IconName::Bell, MUTE_SESSION_TOOLTIP)
        );
        assert_eq!(
            attention_toggle(SessionAttention::Muted),
            (IconName::BellOff, UNMUTE_SESSION_TOOLTIP)
        );
    }
}
