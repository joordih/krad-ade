mod panes;
mod tab_look;
mod tab_menu;
mod tab_motion;
mod tab_peek;
mod tab_picker;

pub(in crate::environment_shell) use tab_motion::entering_tab;
pub(in crate::environment_shell) use tab_picker::tab_picker_shell;

use tab_look::{
    sweep_color, tab_badge, tab_marks, tab_tile, working_sweep, BadgeLook, StateDot,
    TAB_HOVER_GROUP,
};

use panes::{pane_px, PANE_STRIP_H};
pub(super) use panes::{DraggedTab, PaneDrag};

use gpui_kit::component::InteractiveElementExt as _;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    div, px, rgb, transparent_black, AnyElement, AppContext as _, ClickEvent, Context, Div,
    FontWeight, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseUpEvent,
    ParentElement, Pixels, Point, SharedString, Stateful, StatefulInteractiveElement, Styled,
    Window,
};
use krad_domain::{leading_record, GridSize, ProcessRun, ProgramRecord};
use krad_domain::{AgentPreset, AgentState, FileView, PaneId, SessionPanes, TerminalId, UnitRect};

use super::context_menu::{MenuAction, MenuEntry, MenuPlacement};
use super::sessions_view::session_terminals;
use super::terminal_body::{
    body_grid, BodyGeometry, BodyLook, BODY_PAD_TOP, BODY_PAD_X, TERMINAL_FONT_PX, TERMINAL_LINE_PX,
};
use super::terminal_card::error_line;
use super::terminal_status::CardStatus;
use super::{EnvironmentShell, LiveEnv};
use crate::components::{
    card, harness_icon, icon, tooltip_view, Button, ButtonVariant, CenteredEmpty, EmptyState,
    IconName,
};
use crate::terminal_theme::terminal_colors;
use crate::theme::{
    mono_family, palette, row_fill, row_shadow, Palette, CAPSULE_H, CAPSULE_PAD, LINE_SM,
    RADIUS_LG, RADIUS_XS, SPACE_0_5, SPACE_1, SPACE_1_5, SPACE_2, TAB_H, TAB_STRIP_MARGIN, TEXT_SM,
    TEXT_XS,
};

const TAB_MIN_W: f32 = 110.0;
const TAB_DIVIDER_W: f32 = 1.0;
const TAB_DIVIDER_H: f32 = 14.0;
const CLOSE_BUTTON: f32 = 18.0;
const STATUS_ICON: f32 = 12.0;
const DIRTY_DOT: f32 = 6.0;
const PROGRESS_SUFFIX: &str = "%";
const HINT_SEPARATOR: &str = ": ";
const UNZOOMED: f32 = 1.0;
const TERMINAL_TAB_PREFIX: &str = "session-tab";
const TAB_CLOSE_PREFIX: &str = "session-tab-close";
const BTN_ADD_TAB: &str = "session-add-tab";
const ADD_TAB_TOOLTIP: &str = "New chat (right-click for a terminal)";
const CLOSE_TAB_TOOLTIP: &str = "Close tab";
const REMOVE_LEAD_LABEL: &str = "Remove lead";
const BTN_NEW_SESSION: &str = "session-pane-new-session";
const NEW_SESSION_LABEL: &str = "New session";
const BTN_NEW_GROUP: &str = "session-pane-new-group";
const NEW_GROUP_LABEL: &str = "Choose a folder…";
const NO_GROUP_TITLE: &str = "Create a group first";
const NO_GROUP_TEXT: &str = "Sessions live in a group: pick the folder its agents work in.";
const NO_SESSION_TITLE: &str = "No session yet";
const NO_SESSION_TEXT: &str =
    "A group starts empty. Open a session to work in it with shells, agents and a lead.";
const EMPTY_TITLE: &str = "No tabs yet";
const EMPTY_TEXT: &str = "Open a shell or an agent with the + button.";
const NO_FILE_TITLE: &str = "No open files";
const NO_FILE_TEXT: &str = "Open one from the file tree or with quick open.";

#[derive(Clone, Copy, PartialEq, Eq)]
enum StripPlace {
    TopBar,
    Pane,
}

fn shown_tab(
    terminals: &[TerminalId],
    focused: Option<TerminalId>,
    last: Option<TerminalId>,
) -> Option<TerminalId> {
    focused
        .filter(|id| terminals.contains(id))
        .or_else(|| last.filter(|id| terminals.contains(id)))
        .or_else(|| terminals.first().copied())
}

impl LiveEnv {
    fn session_tabs(&self) -> Vec<TerminalId> {
        let Some(session) = self.data.current_session() else {
            return Vec::new();
        };
        let lead = session.lead.as_ref().and_then(|lead| lead.terminal);
        lead.into_iter()
            .chain(session_terminals(session).filter(|id| Some(*id) != lead))
            .collect()
    }

    pub(super) fn shown_tab(&self) -> Option<TerminalId> {
        let last = self
            .data
            .current_session()
            .and_then(|session| session.tabs.active_tab())
            .and_then(|tab| tab.tiles.first())
            .map(|tile| tile.id);
        shown_tab(&self.session_tabs(), self.focused, last)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::environment_shell) enum TabWidth {
    Fill,
    Fit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TabTrailing {
    Close,
    CloseOnHover,
}

impl TabTrailing {
    const fn of(shown: bool) -> Self {
        if shown {
            Self::Close
        } else {
            Self::CloseOnHover
        }
    }
}

pub(super) fn tab_shell(
    id: impl Into<gpui_kit::ElementId>,
    shown: bool,
    width: TabWidth,
    pal: &Palette,
    cx: &gpui_kit::App,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .flex()
        .flex_row()
        .map(|tab| match width {
            TabWidth::Fill => tab.flex_1().min_w(px(TAB_MIN_W)),
            TabWidth::Fit => tab.flex_none().pr(px(SPACE_2)),
        })
        .items_center()
        .gap(px(SPACE_1_5))
        .h(px(TAB_H))
        .pl(px(SPACE_1))
        .pr(px(SPACE_1))
        .rounded_full()
        .cursor_pointer()
        .text_size(px(TEXT_SM))
        .line_height(px(LINE_SM))
        .text_color(rgb(if shown {
            pal.text_strong
        } else {
            pal.text_muted
        }))
        .border_1()
        .border_color(transparent_black())
        .when(shown, |tab| {
            tab.font_weight(FontWeight::MEDIUM)
                .bg(row_fill(pal, cx))
                .border_color(pal.divider)
                .shadow(row_shadow(pal, cx))
        })
        .when(!shown, |tab| {
            tab.hover(|style| style.bg(pal.bg_hover).text_color(rgb(pal.text_default)))
        })
}

pub(in crate::environment_shell) fn tab_capsule(
    tabs: Vec<AnyElement>,
    width: TabWidth,
    pal: &Palette,
) -> gpui_kit::Div {
    div()
        .flex()
        .flex_row()
        .map(|capsule| match width {
            TabWidth::Fill => capsule.flex_1(),
            TabWidth::Fit => capsule.flex_none().max_w_full(),
        })
        .min_w_0()
        .items_center()
        .h(px(CAPSULE_H))
        .p(px(CAPSULE_PAD))
        .rounded_full()
        .bg(pal.bg_hover)
        .overflow_hidden()
        .children(tabs)
}

pub(in crate::environment_shell) fn tab_divider(pal: &Palette) -> AnyElement {
    div()
        .flex_none()
        .w(px(TAB_DIVIDER_W))
        .h(px(TAB_DIVIDER_H))
        .mx(px(SPACE_0_5))
        .bg(pal.divider)
        .into_any_element()
}

pub(in crate::environment_shell) fn divides(index: usize, shown: Option<usize>) -> bool {
    shown.is_none_or(|shown| shown != index && shown != index + 1)
}

fn position_of(event: &ClickEvent) -> (f32, f32) {
    let Point { x, y }: Point<Pixels> = event.position();
    (x.as_f32(), y.as_f32())
}

fn edits_unsaved(live: &LiveEnv, id: TerminalId) -> bool {
    live.editors
        .get(&id)
        .is_some_and(super::file_tab::FileEditor::is_dirty)
}

fn leading_program(live: &LiveEnv, id: TerminalId) -> Option<&ProgramRecord> {
    live.program
        .get(&id)
        .and_then(|records| leading_record(records))
}

fn with_program_progress(
    tab: Stateful<Div>,
    record: Option<&ProgramRecord>,
    pal: &Palette,
) -> Stateful<Div> {
    let progress = record
        .and_then(|record| record.progress)
        .map(|progress| format!("{}{PROGRESS_SUFFIX}", progress.percent()));
    tab.when_some(progress, |tab, progress| {
        tab.child(
            div()
                .flex_none()
                .text_size(px(TEXT_XS))
                .text_color(rgb(pal.text_muted))
                .child(progress),
        )
    })
}

fn program_hint(record: &ProgramRecord) -> Option<String> {
    let message = record.message.as_ref()?;
    Some(match record.title.as_ref() {
        Some(title) => format!("{title}{HINT_SEPARATOR}{message}"),
        None => message.to_string(),
    })
}

impl EnvironmentShell {
    pub(super) fn session_pane(&self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(hosted) = self.hosted_chat_pane(cx) {
            return hosted;
        }
        let pal = palette(cx);
        let Some(live) = self.envs.get(&self.active) else {
            return div().into_any_element();
        };
        if live.data.groups.is_empty() && live.data.current_session().is_none() {
            let pick = Button::new(BTN_NEW_GROUP)
                .label(NEW_GROUP_LABEL)
                .icon(IconName::FolderAdd)
                .variant(ButtonVariant::Primary)
                .on_click(cx.listener(|this: &mut Self, _, window, cx| {
                    this.prompt_new_group(window, cx);
                }));
            return card(pal, cx)
                .size_full()
                .child(CenteredEmpty::new(NO_GROUP_TITLE, NO_GROUP_TEXT).action(pick))
                .into_any_element();
        }
        if live.data.current_session().is_none() {
            let group = live.selected_group;
            let open = Button::new(BTN_NEW_SESSION)
                .label(NEW_SESSION_LABEL)
                .icon(IconName::Add)
                .variant(ButtonVariant::Primary)
                .on_click(cx.listener(move |this: &mut Self, _, _window, cx| {
                    this.new_session_in(group, cx);
                }));
            return card(pal, cx)
                .size_full()
                .child(CenteredEmpty::new(NO_SESSION_TITLE, NO_SESSION_TEXT).action(open))
                .into_any_element();
        }
        if self.editing() && self.shown_panes(live).is_none() {
            return card(pal, cx)
                .size_full()
                .child(EmptyState::new(IconName::File, NO_FILE_TITLE, NO_FILE_TEXT))
                .into_any_element();
        }
        if live.session_tabs().is_empty() {
            return card(pal, cx)
                .size_full()
                .child(EmptyState::new(IconName::Layers, EMPTY_TITLE, EMPTY_TEXT))
                .into_any_element();
        }
        self.session_panes_view(live, cx)
    }

    pub(super) fn top_bar_tabs(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let live = self.envs.get(&self.active)?;
        let panes = self.shown_panes(live)?;
        let [pane] = panes.panes.as_slice() else {
            return None;
        };
        let id = pane.id;
        Some(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .min_w_0()
                .h_full()
                .occlude()
                .on_drop(
                    cx.listener(move |this: &mut Self, dragged: &DraggedTab, _, cx| {
                        let tab = dragged.id;
                        this.edit_panes(cx, |panes| {
                            panes.move_tab(tab, id, usize::MAX).unwrap_or_default();
                        });
                    }),
                )
                .child(self.pane_strip(live, &panes, id, StripPlace::TopBar, cx))
                .into_any_element(),
        )
    }

    fn pane_strip(
        &self,
        live: &LiveEnv,
        panes: &SessionPanes,
        pane: PaneId,
        place: StripPlace,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let shown = panes.pane(pane).and_then(|pane| pane.shown);
        let pal = palette(cx);
        let ids = panes.pane(pane).map_or_default(|pane| pane.tabs.clone());
        let shown_index = shown.and_then(|shown| ids.iter().position(|id| *id == shown));
        let mut tabs: Vec<AnyElement> = Vec::new();
        for (index, id) in ids.iter().copied().enumerate() {
            if index > 0 && divides(index - 1, shown_index) {
                tabs.push(tab_divider(pal));
            }
            let tab = self
                .terminal_tab(live, id, shown == Some(id), cx)
                .or_else(|| Self::guest_tab(live, id, shown == Some(id), cx));
            tabs.extend(tab.map(|tab| entering_tab(id, tab)));
        }
        let picker = self.tab_picker_button(live, pane, &ids, shown, cx);
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(SPACE_0_5))
            .map(|strip| match place {
                StripPlace::TopBar => strip.flex_1().min_w_0().h_full(),
                StripPlace::Pane => strip
                    .flex_none()
                    .h(px(PANE_STRIP_H))
                    .px(px(TAB_STRIP_MARGIN)),
            })
            .child(picker)
            .child(tab_capsule(tabs, TabWidth::Fill, pal))
            .when(!self.editing(), |strip| {
                strip.child(Self::add_tab_button(pane, cx))
            })
            .into_any_element()
    }

    fn add_tab_button(pane: PaneId, cx: &mut Context<Self>) -> AnyElement {
        div()
            .occlude()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this: &mut Self, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.open_harness_menu(event.position, MenuPlacement::Below, cx);
                }),
            )
            .child(
                Button::new((BTN_ADD_TAB, u64::from(pane.0)))
                    .icon(IconName::Add)
                    .small()
                    .tooltip(ADD_TAB_TOOLTIP)
                    .on_click(cx.listener(move |this: &mut Self, _, _, cx| {
                        this.pane_target = Some(pane);
                        this.add_chat_tab(cx);
                    })),
            )
            .into_any_element()
    }

    pub(in crate::environment_shell) fn terminal_tab(
        &self,
        live: &LiveEnv,
        id: TerminalId,
        shown: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let pal = palette(cx);
        let node = live.data.nodes.iter().find(|node| node.id == id)?;
        let session = live.sessions.get(&id);
        let preset = session
            .and_then(|session| session.harness)
            .or(node.harness)
            .unwrap_or(AgentPreset::Shell);
        let leads = live.data.session_led_by(id).is_some();
        let file = node.file.as_ref();
        let preview = file.is_some_and(|file| !file.pinned);
        let dirty = edits_unsaved(live, id);
        let (mark, mark_color) = if leads {
            (IconName::Crown, pal.text_default)
        } else if file.is_some() {
            (IconName::File, pal.text_muted)
        } else {
            harness_icon(preset, pal)
        };
        let program = leading_program(live, id);
        let status = CardStatus::of(node.state, session).with_program(program);
        let on_chat = live.chats.contains_key(&id);
        let in_cloud = self.cloud_placement_of(&live.data.name, id).is_some();
        let is_file = file.is_some();
        let working = status == CardStatus::Agent(AgentState::Working);
        let peeks = !is_file && preset != AgentPreset::Shell;
        let badge = tab_badge(
            BadgeLook::of(preset, leads, is_file, pal),
            StateDot::of(status.kind()),
            shown,
            pal,
        );
        let title = self.title_label(id, &node.title);
        let peek = peeks.then(|| SharedString::from(title.clone()));
        let dragged = DraggedTab::new(id, title.clone(), mark, mark_color, cx.entity().downgrade());
        Some(
            tab_tile((TERMINAL_TAB_PREFIX, id.as_u64()), shown, cx)
                .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
                .on_mouse_up(
                    MouseButton::Middle,
                    cx.listener(move |this: &mut Self, _: &MouseUpEvent, window, cx| {
                        this.request_close_tab(id, window, cx);
                    }),
                )
                .on_click(
                    cx.listener(move |this: &mut Self, event: &ClickEvent, window, cx| {
                        if is_file {
                            this.show_file_tab(id, cx);
                        } else if this.editing() {
                            this.show_editor_chat(id, cx);
                        } else if shown {
                            this.open_terminal_tab_menu(id, position_of(event), cx);
                        } else {
                            this.show_terminal_tab(id, window, cx);
                        }
                    }),
                )
                .when(preview, |tab| {
                    tab.on_double_click(cx.listener(move |this: &mut Self, _, _, cx| {
                        this.pin_file_tab(id, cx);
                    }))
                })
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this: &mut Self, event: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        let position = (event.position.x.as_f32(), event.position.y.as_f32());
                        this.open_terminal_tab_menu(id, position, cx);
                    }),
                )
                .child(badge)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .when(preview, Styled::italic)
                        .child(title),
                )
                .when(dirty, |tab| {
                    tab.child(
                        div()
                            .flex_none()
                            .size(px(DIRTY_DOT))
                            .rounded_full()
                            .bg(rgb(pal.text_default)),
                    )
                })
                .map(|tab| with_program_progress(tab, program, pal))
                .children(
                    tab_marks(on_chat, in_cloud)
                        .map(|glyph| icon(glyph, STATUS_ICON, pal.text_muted)),
                )
                .map(|tab| Self::with_tab_tooltip(tab, id, peek, program, cx))
                .child(Self::close_tab_button(id, TabTrailing::of(shown), cx))
                .when(working, |tab| {
                    tab.child(working_sweep(id, sweep_color(preset, pal)))
                })
                .into_any_element(),
        )
    }

    fn with_tab_tooltip(
        tab: Stateful<Div>,
        id: TerminalId,
        peek: Option<SharedString>,
        program: Option<&ProgramRecord>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let hint = program.and_then(program_hint);
        if let Some(fallback) = peek {
            let fallback = hint.map_or(fallback, SharedString::from);
            return Self::with_peek(tab, id, fallback, cx);
        }
        let Some(hint) = hint else {
            return tab;
        };
        tab.tooltip(move |_, cx| tooltip_view(hint.clone().into(), cx))
    }

    fn with_peek(
        tab: Stateful<Div>,
        id: TerminalId,
        fallback: SharedString,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let shell = cx.entity().downgrade();
        tab.tooltip(move |_, cx| {
            tab_peek::tab_peek_view(&shell, id, cx)
                .unwrap_or_else(|| tooltip_view(fallback.clone(), cx))
        })
    }

    fn close_tab_button(
        id: TerminalId,
        trailing: TabTrailing,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pal = palette(cx);
        div()
            .id((TAB_CLOSE_PREFIX, id.as_u64()))
            .when(trailing == TabTrailing::CloseOnHover, |button| {
                button
                    .invisible()
                    .group_hover(TAB_HOVER_GROUP, Styled::visible)
            })
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(CLOSE_BUTTON))
            .rounded(px(RADIUS_XS))
            .hover(|style| style.bg(pal.bg_hover))
            .tooltip(|_, cx| tooltip_view(CLOSE_TAB_TOOLTIP.into(), cx))
            .on_click(cx.listener(move |this: &mut Self, _, window, cx| {
                cx.stop_propagation();
                this.request_close_tab(id, window, cx);
            }))
            .child(icon(IconName::Close, STATUS_ICON, pal.text_muted))
            .into_any_element()
    }

    fn pane_body(
        &self,
        live: &LiveEnv,
        id: TerminalId,
        rect: UnitRect,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(chat) = live.chats.get(&id) {
            return self.surface_chat_body(id, chat, cx);
        }
        let node = live.data.nodes.iter().find(|node| node.id == id);
        if node.is_none() && !live.view.side_panel.holds(id) {
            return div().into_any_element();
        }
        if node.is_some_and(|node| node.kind == krad_domain::NodeKind::Extension) {
            return self.extension_tab_body(id, cx);
        }
        match node
            .and_then(|node| node.file.as_ref())
            .map(|file| &file.view)
        {
            Some(FileView::Edit) => return self.file_tab_body(live, id, cx),
            Some(FileView::Changes | FileView::Commit(_)) => {
                return self.changes_tab_body(live, id, cx);
            }
            None => {}
        }
        let pal = palette(cx);
        let session = live.sessions.get(&id);
        let mono = mono_family(&self.runtime.settings.terminal_font);
        let colors = terminal_colors(cx);
        let text_zoom =
            node.map_or(UNZOOMED, |node| node.text_scale.as_f32()) * self.terminal_font_zoom();
        let (pane_x, pane_y, _, _) = pane_px(rect, self.window_origin(), self.canvas_px);
        let shift = self.activity_shift();
        let geometry = BodyGeometry {
            origin: (
                pane_x + BODY_PAD_X,
                pane_y + self.pane_strip_h() + BODY_PAD_TOP + shift,
            ),
            cell_w: self.cell_width_px.unwrap_or(TERMINAL_FONT_PX) * text_zoom,
            line_h: TERMINAL_LINE_PX * text_zoom,
        };
        let failure = match session.map(|session| session.view.status().run) {
            Some(ProcessRun::Failed { error }) => Some(error_line(&error, pal)),
            Some(ProcessRun::Running | ProcessRun::Exited { .. }) | None => None,
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this: &mut Self, _: &MouseDownEvent, window, cx| {
                    this.focus_pane(window, cx);
                    this.focus_terminal(id, cx);
                    cx.notify();
                }),
            )
            .children(failure)
            .child(div().flex_none().mt(px(shift)))
            .child(Self::terminal_body(
                id,
                session,
                self.terminal_images(id),
                BodyLook {
                    geometry,
                    ligatures: self.runtime.settings.terminal_font.ligatures,
                    zoom: UNZOOMED,
                    text_zoom,
                    focused: true,
                    corner: RADIUS_LG,
                },
                &mono,
                &colors,
                cx,
            ))
            .into_any_element()
    }

    fn open_terminal_tab_menu(
        &mut self,
        id: TerminalId,
        position: (f32, f32),
        cx: &mut Context<Self>,
    ) {
        let mut entries = self.surface_menu(id);
        let led = self
            .envs
            .get(&self.active)
            .and_then(|live| live.data.session_led_by(id));
        if let Some(session) = led {
            entries.push(MenuEntry::item(
                REMOVE_LEAD_LABEL,
                Some(IconName::Crown),
                MenuAction::DismissLead(session),
            ));
            entries.push(MenuEntry::Separator);
        }
        entries.extend(self.tab_menu(id));
        self.open_menu(position, MenuPlacement::Below, entries, cx);
    }

    pub(super) fn switch_surface(
        &mut self,
        id: TerminalId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let live = self.envs.get(&self.active);
        let on_chat = live.is_some_and(|live| live.chats.contains_key(&id));
        let reopens = live
            .and_then(|live| live.data.nodes.iter().find(|node| node.id == id))
            .is_some_and(|node| node.harness.is_some_and(AgentPreset::reopens_as_chat));
        if reopens && !on_chat {
            self.return_to_chat(id, cx);
        } else if on_chat {
            self.switch_to_terminal(id, cx);
        } else {
            self.switch_to_chat(id, window, cx);
        }
    }

    pub(super) fn show_terminal_tab(
        &mut self,
        id: TerminalId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus_pane(window, cx);
        self.focus_terminal(id, cx);
        cx.notify();
    }

    pub(super) fn sync_session_grid(&mut self, window: &mut Window) {
        let cell_width = self.cell_width(window);
        let font_zoom = self.terminal_font_zoom();
        let size = self.canvas_px;
        let strip_h = self.pane_strip_h();
        let env = self.active.clone();
        let Some(live) = self.envs.get(&env) else {
            return;
        };
        let Some(session) = live.data.current_session() else {
            return;
        };
        let grids: Vec<(TerminalId, GridSize)> = session
            .panes
            .layout()
            .into_iter()
            .filter_map(|(pane, rect)| Some((session.panes.pane(pane)?.shown?, rect)))
            .map(|(id, rect)| {
                let (_, _, width, height) = pane_px(rect, (0.0, 0.0), size);
                let text_scale = live
                    .data
                    .nodes
                    .iter()
                    .find(|node| node.id == id)
                    .map_or(UNZOOMED, |node| node.text_scale.as_f32())
                    * font_zoom;
                (
                    id,
                    body_grid(width, height, strip_h, cell_width, text_scale),
                )
            })
            .collect();
        for (id, grid) in grids {
            self.resize_terminal(&env, id, grid);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: TerminalId = TerminalId(1);
    const TWO: TerminalId = TerminalId(2);
    const ELSEWHERE: TerminalId = TerminalId(9);

    #[test]
    fn only_the_shown_tab_keeps_its_close_button_the_rest_show_it_on_hover() {
        assert_eq!(TabTrailing::of(true), TabTrailing::Close);
        assert_eq!(TabTrailing::of(false), TabTrailing::CloseOnHover);
    }

    #[test]
    fn the_focused_terminal_of_the_session_is_shown() {
        assert_eq!(shown_tab(&[ONE, TWO], Some(TWO), Some(ONE)), Some(TWO));
    }

    #[test]
    fn a_terminal_of_another_session_falls_back_to_the_first_tab() {
        assert_eq!(shown_tab(&[ONE, TWO], Some(ELSEWHERE), None), Some(ONE));
        assert_eq!(shown_tab(&[], Some(ONE), None), None);
    }

    #[test]
    fn a_focused_system_terminal_keeps_the_tab_last_shown() {
        assert_eq!(
            shown_tab(&[ONE, TWO], Some(ELSEWHERE), Some(TWO)),
            Some(TWO)
        );
    }

    #[test]
    fn no_rule_touches_the_shown_tab() {
        assert!(!divides(0, Some(1)), "left of the shown tab");
        assert!(!divides(1, Some(1)), "right of the shown tab");
        assert!(divides(2, Some(1)));
        assert!(divides(0, None));
    }
}
