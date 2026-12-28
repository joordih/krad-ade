mod changes;
pub(crate) mod context;
pub(crate) use changes::{list_width as changed_files_width, PreparedDetail};
pub(crate) mod header;
mod panes;
mod side;
pub(crate) use side::{Comparison, SidePreferences};
pub(crate) mod terminal;
use crate::{
    runtime::profile::{Environment, Group, Pane, Session, Transcript, TranscriptPage},
    ui::tokens::{ink, label, DIM},
    ui::widgets::{font, panel, BODY},
    ui::Load,
};
use krad_domain::{EnvironmentName, NodeKind};
use krad_protocol::AgentRef;
use rune::{col, row, text, tok::Family, El, ScrollSpec};

pub(crate) const REVIEW_CHANGES: &str = "Review session changes";

pub(crate) fn supports_changes(group: &Group, session: &Session) -> bool {
    session.id.is_some()
        && session.placement.is_none()
        && krad_domain::is_rooted(&group.root)
        && krad_domain::parse_wsl_path(&group.root).is_none()
        && !session.panes.iter().any(|pane| pane.cloud)
}

pub(crate) fn in_side_panel(session: &Session, index: usize) -> bool {
    session
        .panes
        .get(index)
        .is_some_and(|pane| pane.kind == NodeKind::Terminal && !pane.cloud)
        && session.panes.iter().any(|pane| pane.kind == NodeKind::Chat)
        && session
            .layout
            .as_ref()
            .is_none_or(|layout| layout.panes.len() < 2)
}

const GAP: f32 = side::DIVIDER;
const LINE_HEIGHT: f32 = 20.;
const FONT_SIZE: f32 = 13.;

#[derive(Default)]
pub(crate) struct Model {
    pub(crate) pane_preview: Option<(krad_domain::DividerId, f32)>,
    pub(crate) changes: changes::Model,
    pub(crate) terminal: terminal::Model,
    pub(crate) split: terminal::split::Split,
    side: side::State,
    pub(crate) hidden: std::collections::HashSet<krad_domain::TerminalId>,
    pub(crate) editor_shell: Option<krad_domain::TerminalId>,
    selected: Option<usize>,
    previous: Option<usize>,
    header_menu: bool,
    tools: header::tools::Tools,
    transcript: Load<TranscriptPage>,
    older: Load<TranscriptPage>,
    source: Option<Transcript>,
}

impl Model {
    pub(crate) fn saved_page(&self) -> Option<&TranscriptPage> {
        match &self.transcript {
            Load::Ready(page) if !page.messages.is_empty() => Some(page),
            _ => None,
        }
    }

    pub(crate) fn toggle_menu(&mut self) {
        self.header_menu = !self.header_menu;
    }
    pub(crate) fn close_menu(&mut self) -> bool {
        std::mem::take(&mut self.header_menu)
            | (std::mem::take(&mut self.tools) != header::tools::Tools::Closed)
    }
    #[cfg(any(test, debug_assertions))]
    pub(crate) fn snapshot_tools(&mut self) {
        self.tools = header::tools::Tools::Showing(header::tools::Topic::Plugins);
    }
    pub(crate) fn tools_open(&self) -> bool {
        self.tools != header::tools::Tools::Closed
    }
    pub(crate) fn select_pane(&mut self, index: usize) {
        if self.selected != Some(index) {
            self.side.context = None;
            self.previous = self.selected;
        }
        self.selected = Some(index);
    }
    pub(crate) fn poll(
        &mut self,
        session: &Session,
        fallback: bool,
        window: usize,
        tx: &mut rune::Tx,
    ) -> bool {
        let docked = self.dock_selected(session);
        let source = self
            .active(session)
            .and_then(|i| session.panes.get(i))
            .and_then(|p| p.transcript.as_ref())
            .filter(|_| fallback);
        if self.source.as_ref() != source {
            self.source = source.cloned();
            self.transcript = Load::Idle;
            self.older = Load::Idle;
            if let Some(source) = self.source.clone() {
                self.transcript.start(move || source.read());
            }
        }
        let changed = self.transcript.poll(tx) | self.older.poll(tx) | docked;
        if matches!(self.older, Load::Ready(_)) {
            self.transcript = std::mem::take(&mut self.older);
        }
        if let Load::Ready(page) = &self.transcript {
            if page.has_more() && window > page.messages.len() && matches!(self.older, Load::Idle) {
                let page = page.clone();
                self.older.start(move || page.earlier());
                tx.wake_after(std::time::Duration::ZERO);
                return true;
            }
        }
        changed
    }
    pub(crate) fn active(&self, session: &Session) -> Option<usize> {
        let main = |index: &usize| *index < session.panes.len() && !in_side_panel(session, *index);
        self.selected
            .filter(main)
            .or_else(|| self.previous.filter(main))
            .or_else(|| {
                session
                    .focused
                    .and_then(|id| session.panes.iter().position(|pane| pane.id == id))
                    .filter(main)
            })
            .or_else(|| {
                session
                    .panes
                    .iter()
                    .position(|pane| Some(pane.id) == session.last_chat)
            })
            .or_else(|| (0..session.panes.len()).find(main))
    }
    fn dock_selected(&mut self, session: &Session) -> bool {
        let Some(index) = self.selected.filter(|index| in_side_panel(session, *index)) else {
            return false;
        };
        self.selected = self.previous.take();
        self.show_shell(session.panes[index].id);
        true
    }

    pub(crate) fn shell(&self, session: &Session) -> Option<usize> {
        let local = |pane: &Pane| pane.kind == NodeKind::Terminal && !pane.cloud;
        self.editor_shell
            .or(self.side.shell)
            .and_then(|id| {
                session
                    .panes
                    .iter()
                    .position(|pane| pane.id == id && local(pane))
            })
            .or_else(|| {
                self.active(session)
                    .filter(|i| session.panes.get(*i).is_some_and(local))
            })
            .or_else(|| session.panes.iter().position(local))
    }
    pub(crate) fn poll_terminal_search(&mut self, session: &Session, tx: &mut rune::Tx) -> bool {
        self.shell(session)
            .is_some_and(|index| self.terminal.poll_search(&session.panes[index].lines, tx))
    }

    pub(crate) fn poll_terminal(
        &mut self,
        host: &krad_domain::Host,
        env: &Environment,
        group: &Group,
        session: &Session,
        open: impl FnOnce(terminal::Query) -> bool,
        tx: &mut rune::Tx,
    ) -> bool {
        let target = Self::terminal_target(host, env, group, session, self.shell(session));
        let mut changed = false;
        if let Some(query) = self.terminal.sync_target(target) {
            changed = true;
            if !open(query) {
                self.terminal.unavailable();
            }
        }
        self.terminal.poll(tx) || changed
    }
    fn terminal_target(
        host: &krad_domain::Host,
        env: &Environment,
        group: &Group,
        session: &Session,
        index: Option<usize>,
    ) -> Option<terminal::start::Target> {
        if env.local != host.is_local()
            || (!env.local && (!host.is_remote_shell() || host.to_string() != env.host))
            || session.placement.is_some()
            || !krad_domain::is_rooted(&group.root)
        {
            return None;
        }
        let pane = session
            .panes
            .get(index?)
            .filter(|pane| pane.kind == NodeKind::Terminal && !pane.cloud)?;
        Some(terminal::start::Target {
            host: host.clone(),
            key: AgentRef {
                environment: EnvironmentName::new(env.id.clone()),
                terminal: pane.id,
            },
            session: session.id?,
            root: group.root.clone(),
        })
    }
}

fn kind(node: NodeKind) -> &'static str {
    match node {
        NodeKind::Terminal => "Terminal",
        NodeKind::Chat => "Chat",
        NodeKind::File => "File",
        NodeKind::Extension => "Extension",
    }
}

fn title(pane: &Pane) -> &str {
    if pane.title.trim().is_empty() {
        kind(pane.kind)
    } else {
        &pane.title
    }
}

fn empty(message: &'static str) -> El {
    col()
        .key("session-empty")
        .grow(1.)
        .center()
        .child(label(message, FONT_SIZE, DIM))
}

fn history(model: &Model, chat: &crate::features::chat::Model, index: usize, pane: &Pane) -> El {
    if pane.transcript.is_some() && model.source.is_some() {
        if model.source != pane.transcript {
            return empty("Loading conversation…");
        }
        match &model.transcript {
            Load::Ready(saved) if !saved.messages.is_empty() => {
                use crate::features::chat::Earlier;
                let earlier = match &model.older {
                    Load::Pending(_) => Earlier::Loading,
                    Load::Idle if saved.has_more() => Earlier::Local,
                    _ => Earlier::None,
                };
                let timeline =
                    crate::features::chat::saved_timeline(chat, &saved.messages, earlier);
                if let Load::Failed(reason) = &model.older {
                    return col()
                        .grow(1.)
                        .min_h(0.)
                        .child(label(reason.clone(), FONT_SIZE, DIM))
                        .child(timeline);
                }
                return timeline;
            }
            Load::Failed(_) => return empty("Could not read the saved conversation"),
            Load::Idle | Load::Pending(_) => return empty("Loading conversation…"),
            Load::Ready(_) => {}
        }
    }
    if pane.lines.is_empty() {
        return empty(match pane.kind {
            NodeKind::Terminal => "No saved terminal history",
            NodeKind::Chat => "No saved messages in this session snapshot",
            NodeKind::File => "File contents are not stored in this session snapshot",
            NodeKind::Extension => "No saved extension output",
        });
    }
    let scale = pane.text_scale.as_f32();
    let body_font = font(FONT_SIZE * scale, 400.)
        .family(Family::Mono)
        .lh(LINE_HEIGHT * scale);
    let history = col()
        .key(format!("history-{index}"))
        .grow(1.)
        .min_h(0.)
        .px(16.)
        .py(12.)
        .scroll(ScrollSpec::stick_bottom());
    let lines = std::sync::Arc::clone(&pane.lines);
    history.child(
        col()
            .selection_group(true)
            .w_full()
            .growth(rune::GrowthSpec::default())
            .virtual_rows_version((lines.len(), scale.to_bits()))
            .virtual_rows(
                lines.len(),
                LINE_HEIGHT * scale,
                move |_: &crate::State, row| format!("history-{index}-{row}").into(),
                move |_: &crate::State, row| {
                    text(lines[row].clone())
                        .font(body_font)
                        .color(ink(BODY))
                        .min_h(LINE_HEIGHT * scale)
                        .w_full()
                        .wrap()
                        .selectable(true)
                },
            ),
    )
}

pub(crate) struct Aside<'a> {
    pub(crate) items: Vec<crate::runtime::extensions::DockItem>,
    pub(crate) shown: Option<(String, &'a dyn Fn() -> El)>,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Frame<'a> {
    pub(crate) neighbors: Option<(&'a crate::shell::Model, &'a str, f32)>,
    pub(crate) split: Option<fn(&mut crate::shell::Model)>,
    pub(crate) file: Option<&'a dyn Fn(&krad_domain::OpenFile) -> El>,
    pub(crate) extension: Option<&'a dyn Fn(krad_domain::TerminalId) -> El>,
    pub(crate) aside: Option<&'a Aside<'a>>,
    pub(crate) mark: Option<&'a dyn Fn() -> Option<El>>,
    pub(crate) agents: Option<&'a dyn Fn(f32) -> El>,
    pub(crate) artifacts: Option<&'a dyn Fn() -> El>,
    pub(crate) files: Option<&'a dyn Fn(f32) -> El>,
    pub(crate) tools: Option<header::tools::Offer<'a>>,
    pub(crate) terminal_offer: Option<&'a dyn Fn() -> Option<El>>,
    pub(crate) rename: Option<fn(&mut crate::shell::Model, &mut rune::Tx)>,
    pub(crate) metrics: header::Metrics,
    pub(crate) samples: &'a [u64],
    pub(crate) can_create: bool,
    pub(crate) can_draft: bool,
    pub(crate) width: f32,
    pub(crate) docked: bool,
}

fn chat_header(
    model: &Model,
    (group, session): (&Group, &Session),
    status: &str,
    frame: &Frame<'_>,
    overflow: header::Overflow,
    is_chat: bool,
    placement: Option<side::Placement>,
) -> El {
    let gauge = (is_chat && !frame.metrics.shown()).then(|| {
        context::trigger(
            row()
                .key(header::READOUT)
                .child(crate::ui::charts::ring(&[], 16.).key(header::ACTIVITY)),
            frame.metrics,
        )
    });
    let tools = frame
        .tools
        .filter(|_| is_chat)
        .map(|_| header::tools::button(model.tools));
    let open = match placement {
        Some(side::Placement::Closed { wide }) => Some(side::open_button(wide)),
        _ => None,
    };
    header::view_rich(
        group,
        session,
        status,
        frame.metrics,
        frame.docked,
        Some(overflow),
    )
    .children(gauge)
    .children(tools)
    .children(open)
    .key("session-header")
}

pub(crate) fn view<'a>(
    model: &Model,
    chat: &crate::features::chat::Model,
    group: &Group,
    session: &Session,
    conversation: impl FnOnce() -> (&'a str, Option<El>),
    frame: &Frame<'_>,
) -> El {
    let active = model.active(session);
    let room = frame.width;
    let placement = model.placement(room, session);
    let body = row().grow(1.).min_w(0.).h_full();
    if let Some(cover @ side::Placement::Cover(_)) = placement {
        let cover = row()
            .key("session-cover")
            .grow(1.)
            .min_w(0.)
            .h_full()
            .on_mount(|s: &mut crate::State, _: &mut rune::Tx| s.home.chat_covers += 1)
            .on_unmount(|s: &mut crate::State, _: &mut rune::Tx| {
                s.home.chat_covers = s.home.chat_covers.saturating_sub(1);
            })
            .child(side::view(model, group, session, cover, frame));
        return body.child(cover);
    }
    let file = active
        .and_then(|index| session.panes.get(index)?.file.as_deref())
        .zip(frame.file);
    let attached = active.is_some_and(|index| {
        model.shell(session) == Some(index) && model.terminal.attached(session.panes[index].id)
    });
    let extension = active
        .and_then(|index| session.panes.get(index))
        .filter(|pane| pane.kind == NodeKind::Extension)
        .zip(frame.extension);
    let (status, live) = if file.is_some() || extension.is_some() || attached {
        (header::LIVE, None)
    } else {
        conversation()
    };
    let beside = matches!(placement, Some(side::Placement::Beside(_)));
    let overflow = header::Overflow {
        split: frame.split,
        review: frame.can_create && supports_changes(group, session),
        open: model.header_menu,
        rename: frame.rename,
        toggle: |s| s.home.detail.toggle_menu(),
        new_session: frame.can_create.then_some(|s, tx| s.home.new_chat(tx)),
    };
    let is_chat = active.is_some_and(|index| session.panes[index].kind == NodeKind::Chat);
    let mut content = panel()
        .key("session-chat")
        .w(0.)
        .grow(1.)
        .min_w(0.)
        .shrink()
        .child(chat_header(
            model,
            (group, session),
            status,
            frame,
            overflow,
            is_chat,
            placement,
        ));
    if let Some(index) = active {
        let pane = &session.panes[index];
        let is_draft = file.is_none() && extension.is_none() && live.is_none() && frame.can_draft;
        let shows_terminal =
            !beside || !model.terminal_tab() || model.split_index(session).is_some();
        content = content.child(if let Some((path, view)) = file {
            view(path)
        } else if let Some((pane, view)) = extension {
            view(pane.id)
        } else if let Some(chat) = live {
            chat.key("session-live-chat")
        } else if shows_terminal && model.shell(session) == Some(index) {
            terminal::view(&model.terminal, Some(pane)).key("terminal-content")
        } else {
            history(model, chat, index, pane)
        });
        if is_draft {
            content = content.child(
                col()
                    .w_full()
                    .items_center()
                    .child(crate::features::chat::draft_only(chat)),
            );
        }
    } else {
        content = content.child(empty("No saved panes"));
    }
    let content = panes::arrange(model, session, content, frame, room, placement);
    let body = body.child(content);
    let body = body
        .children(placement.map(|placement| side::view(model, group, session, placement, frame)));
    with_menus(model, body, frame.tools.filter(|_| is_chat), overflow)
}

fn with_menus(
    model: &Model,
    body: El,
    tools: Option<header::tools::Offer<'_>>,
    overflow: header::Overflow,
) -> El {
    body.children(
        tools
            .filter(|_| model.tools_open())
            .map(|offer| header::tools::menu(model.tools, offer)),
    )
    .children(overflow.open.then(|| header::menu(overflow)))
}

#[cfg(test)]
mod tests;
