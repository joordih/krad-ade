use super::{changes, Model, GAP};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    runtime::profile::{Group, Session},
    ui::tokens::{button, icon, ink, DIM, SOFT},
    ui::widgets::panel,
    State as App,
};
mod bar;
mod patches;
use krad_store::{SidePanelChoice, SideTab};
pub(crate) use patches::Comparison;
use rune::{el, row, Cursor, Drag, El, Phase, Tx};

pub(super) const DIVIDER: f32 = 8.;
const CHAT_MIN: f32 = 500.;
const SIDE_MIN: f32 = 320.;
const SIDE_MAX: f32 = 600.;
const STEP: f32 = 16.;
const CONTROL: f32 = 28.;

const GRIP: (f32, f32) = (2., 32.);
const GRIP_ALPHA: f32 = 0.5;
pub(crate) const OPEN: &str = "Show side panel";
pub(crate) const CLOSE: &str = "Hide side panel";
pub(crate) const RESIZE: &str = "Resize side panel";
const OPEN_ICON: Mark = Mark::new(Glyph::Panel, "M2 2h12v12H2zM10 2v12");
const CLOSE_ICON: Mark = Mark::new(Glyph::ChevronRight, "M6 3l5 5-5 5");
const REFRESH_ICON: Mark = Mark::new(Glyph::Refresh, "M3 8a5 5 0 1 0 1.5-3.5M3 2.5v2.5h2.5");

#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout {
    width: f32,
    beside: bool,
    cover: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            width: SIDE_MAX,
            beside: false,
            cover: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Span {
    pub(super) width: f32,
    max: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Placement {
    Beside(Span),
    Cover(f32),
    Closed { wide: bool },
}

impl Layout {
    fn place(self, room: f32) -> Placement {
        let max = (room - CHAT_MIN - GAP).min(SIDE_MAX);
        let wide = max >= SIDE_MIN;
        if wide && self.beside {
            Placement::Beside(Span {
                width: self.width.clamp(SIDE_MIN, max),
                max,
            })
        } else if !wide && self.cover {
            Placement::Cover(room)
        } else {
            Placement::Closed { wide }
        }
    }

    fn show(&mut self, wide: bool, open: bool) {
        if wide {
            self.beside = open;
        } else {
            self.cover = open;
        }
    }

    fn resize(&mut self, width: f32, max: f32) {
        self.width = width.clamp(SIDE_MIN, max.max(SIDE_MIN));
    }
}

#[derive(Default)]
pub(super) struct State {
    pub(super) context: Option<super::context::Inspector>,
    pub(super) shell: Option<krad_domain::TerminalId>,
    choice: SidePanelChoice,
    shows_extension: bool,
    adding: bool,
    layout: Layout,
    drag: Option<f32>,
    patches: patches::Reader,
    unavailable: Option<String>,
}

pub(crate) struct SidePreferences {
    layout: Layout,
    current: Option<SideTab>,
    shell: Option<krad_domain::TerminalId>,
    selection: changes::Selection,
}

impl Model {
    pub(crate) fn side_preferences(&self) -> SidePreferences {
        SidePreferences {
            layout: self.side.layout,
            current: self.side.current(),
            shell: self.side.shell,
            selection: self.changes.selection(),
        }
    }

    pub(crate) fn restore_side(&mut self, saved: SidePreferences) {
        self.side.layout = saved.layout;
        self.side.shell = saved.shell;
        if let Some(tab) = saved
            .current
            .filter(|tab| self.side.choice.open.contains(tab))
        {
            self.side.choice.current = Some(tab);
        }
        let files = self.changes.arrangement();
        self.changes = changes::Model::restore(saved.selection);
        self.changes.arrange(files);
    }

    pub(crate) fn clear_changes(&mut self) {
        self.invalidate_changes();
        self.side.unavailable = None;
        let files = self.changes.arrangement();
        self.changes = changes::Model::default();
        self.changes.arrange(files);
    }

    pub(crate) fn invalidate_changes(&mut self) {
        self.changes.forget_project();
        self.side.patches = patches::Reader::default();
    }

    pub(crate) fn reset_for_session(&mut self) {
        let width = self.side.layout.width;
        let choice = std::mem::take(&mut self.side.choice);
        let files = self.changes.arrangement();
        *self = Self::default();
        self.changes.arrange(files);
        self.side.layout.width = width;
        self.side.layout.beside = choice.shown;
        self.changes.arrange(choice.files);
        self.side.choice = choice;
    }

    pub(crate) fn review_target(
        &self,
    ) -> Option<(&krad_domain::GitObjectId, &[krad_domain::HunkFingerprint])> {
        Some((self.side.patches.baseline()?, self.changes.fingerprints()?))
    }

    pub(crate) fn change_location(
        &self,
        root: &std::path::Path,
    ) -> Option<(std::path::PathBuf, usize)> {
        let (path, line) = self.changes.edit_target()?;
        Some((self.side.patches.relative_file(root, path)?, line))
    }

    pub(crate) fn project_path(
        &self,
        root: &std::path::Path,
        changed: &std::path::Path,
    ) -> Option<std::path::PathBuf> {
        self.side.patches.relative_file(root, changed)
    }

    pub(crate) fn show_split(&mut self, id: krad_domain::TerminalId, room: f32) {
        self.split.pane = Some(id);
        self.split.start = true;
        self.show_tab(SideTab::Terminal, room);
    }

    fn show_tab(&mut self, tab: SideTab, room: f32) {
        self.side.adding = false;
        self.side.show(tab);
        if let Placement::Closed { wide } = self.side.layout.place(room) {
            self.side.layout.show(wide, true);
        }
    }

    pub(crate) fn show_shell(&mut self, id: krad_domain::TerminalId) {
        self.side.shell = Some(id);
        self.split.pane = None;
        self.side.show(SideTab::Terminal);
        self.side.layout.show(true, true);
        self.side.layout.show(false, true);
    }

    #[cfg(debug_assertions)]
    pub(crate) fn snapshot_side(&mut self, tab: SideTab, adding: bool) {
        self.side.show(tab);
        self.side.layout.show(true, true);
        self.side.adding = adding;
    }

    #[cfg(debug_assertions)]
    pub(crate) fn snapshot_changes(&mut self, view: krad_store::FileView) {
        self.side.patches.pause();
        self.changes = changes::Model::sample(view);
    }

    fn close_side_tab(&mut self, tab: SideTab) {
        self.side.choice.close(tab);
        if tab == SideTab::Context {
            self.side.context = None;
        }
        if self.side.choice.open.is_empty() {
            self.side.layout.show(true, false);
            self.side.layout.show(false, false);
        }
    }

    pub(crate) fn restore_side_panel(&mut self, choice: SidePanelChoice) {
        self.side.layout.beside = choice.shown;
        self.side.choice = choice;
    }

    pub(crate) fn side_panel(&self) -> SidePanelChoice {
        SidePanelChoice {
            shown: self.side.layout.beside,
            files: self.changes.arrangement(),
            ..self.side.choice.clone()
        }
    }

    pub(crate) fn show_changes(&mut self, room: f32, tx: &mut Tx) {
        self.show_tab(SideTab::Changes, room);
        if self.side.patches.loaded() {
            self.invalidate_changes();
        }
        tx.focus(bar::title(SideTab::Changes), true);
    }

    pub(crate) fn toggle_side(&mut self, room: f32, tx: &mut Tx) {
        let (wide, open) = match self.side.layout.place(room) {
            Placement::Closed { wide } => (wide, true),
            Placement::Cover(_) => (false, false),
            Placement::Beside(_) => (true, false),
        };
        self.side.layout.show(wide, open);
        tx.focus(if open { CLOSE } else { OPEN }, true);
    }

    // A session switch can precede the previous panel's unmount callback.
    pub(crate) fn changes_open(&self) -> bool {
        self.shows(SideTab::Changes)
    }

    fn shows(&self, tab: SideTab) -> bool {
        self.side.current() == Some(tab) && (self.side.layout.beside || self.side.layout.cover)
    }

    pub(crate) fn context_open(&self) -> bool {
        self.shows(SideTab::Context)
    }

    pub(super) fn toggle_context(&mut self) -> bool {
        let is_open = self.context_open();
        if !is_open {
            self.side.adding = false;
            self.side.show(SideTab::Context);
        }
        self.side.layout.show(true, !is_open);
        self.side.layout.show(false, !is_open);
        !is_open
    }

    #[cfg(debug_assertions)]
    pub(crate) fn close_context(&mut self) {
        self.close_side_tab(SideTab::Context);
        self.side.layout.show(true, false);
        self.side.layout.show(false, false);
    }

    pub(crate) fn show_agents(&mut self) {
        self.side.adding = false;
        self.side.show(SideTab::Agents);
        self.side.layout.show(true, true);
        self.side.layout.show(false, true);
    }

    pub(crate) fn show_artifacts(&mut self, tx: &mut Tx) {
        self.side.adding = false;
        self.side.show(SideTab::Artifacts);
        self.side.layout.show(true, true);
        self.side.layout.show(false, true);
        tx.focus(bar::title(SideTab::Artifacts), false);
    }

    pub(crate) fn artifacts_open(&self) -> bool {
        self.shows(SideTab::Artifacts)
    }

    #[cfg(test)]
    pub(crate) fn hide_side(&mut self) {
        self.side.layout.show(true, false);
        self.side.layout.show(false, false);
    }

    pub(crate) fn offer_agents(&mut self) -> bool {
        let current = self.side.current();
        let is_taken =
            self.side.shows_extension || current.is_some_and(|tab| tab != SideTab::Agents);
        let shows_another = self.side.layout.beside && is_taken;
        if self.side.adding || shows_another {
            return false;
        }
        self.side.show(SideTab::Agents);
        self.side.layout.show(true, true);
        true
    }

    pub(crate) fn show_extension(&mut self) {
        self.side.adding = false;
        self.side.shows_extension = true;
        self.side.layout.show(true, true);
        self.side.layout.show(false, true);
    }

    pub(crate) const fn keep_extension(&mut self, is_open: bool) {
        self.side.shows_extension = self.side.shows_extension && is_open;
    }

    pub(crate) fn agents_open(&self) -> bool {
        self.shows(SideTab::Agents)
    }

    pub(crate) fn files_open(&self) -> bool {
        self.shows(SideTab::Files)
    }

    pub(crate) fn terminal_tab(&self) -> bool {
        self.side.current() == Some(SideTab::Terminal)
    }

    pub(crate) fn showing_terminal(&self, room: f32) -> bool {
        self.terminal_tab() && !matches!(self.side.layout.place(room), Placement::Closed { .. })
    }

    pub(super) fn placement(&self, room: f32, session: &Session) -> Option<Placement> {
        session.id.map(|_| self.side.layout.place(room))
    }

    pub(crate) fn poll_changes(
        &mut self,
        access: Result<krad_host::HostLink, String>,
        group: &Group,
        session: &Session,
        tx: &mut Tx,
    ) -> bool {
        let link = match access {
            Ok(link) => link,
            Err(reason) => {
                if self.side.unavailable.as_ref() == Some(&reason) {
                    return false;
                }
                self.clear_changes();
                self.side.unavailable = Some(reason.clone());
                self.changes.set_patches(Err(reason));
                return true;
            }
        };
        let resumed = self.side.unavailable.take().is_some();
        if resumed {
            self.clear_changes();
        }
        self.side
            .patches
            .poll(&mut self.changes, &link, group, session, tx)
            || resumed
    }
}

fn layout(s: &mut App) -> &mut Layout {
    &mut s.home.detail.side.layout
}

fn show(wide: bool, open: bool) -> impl Fn(&mut App, &mut Tx) {
    move |s, tx| {
        layout(s).show(wide, open);
        tx.focus(if open { CLOSE } else { OPEN }, true);
    }
}

fn drag(span: Span) -> impl Fn(&mut App, &mut Drag, &mut Tx) {
    move |s, d, _| {
        let side = &mut s.home.detail.side;
        if d.phase == Phase::Down {
            side.drag = Some(span.width);
            return;
        }
        let Some(start) = side.drag else { return };
        let width = if d.cancelled() { start } else { start - d.dx };
        side.resize(width, span.max);
        if d.phase == Phase::Up {
            side.drag = None;
        }
    }
}

fn divider(span: Span) -> El {
    let travel = span.max - SIDE_MIN;
    el().key(RESIZE)
        .label(RESIZE)
        .role("separator")
        .w(GAP)
        .h_full()
        .center()
        .cursor(Cursor::ResizeColumn)
        .hover_fill(crate::ui::theme::wash().alpha(0.06))
        .radius(4.)
        .range_value(f64::from(span.max - span.width), 0., f64::from(travel))
        .range_step(f64::from(STEP))
        .on_step(move |s: &mut App, delta, _| {
            let step = STEP * f32::from(i16::try_from(delta).unwrap_or_default());
            s.home.detail.side.resize(span.width - step, span.max);
        })
        .on_step_limit(move |s: &mut App, end, _| {
            s.home
                .detail
                .side
                .resize(if end { SIDE_MIN } else { span.max }, span.max);
        })
        .on_drag(drag(span))
        .child(
            el().size(GRIP.0, GRIP.1)
                .radius(1.)
                .fill(ink(DIM).alpha(GRIP_ALPHA)),
        )
}

impl State {
    fn current(&self) -> Option<SideTab> {
        self.choice.current().filter(|_| !self.shows_extension)
    }

    fn show(&mut self, tab: SideTab) {
        self.shows_extension = false;
        self.choice.show(tab);
    }

    fn resize(&mut self, width: f32, max: f32) {
        self.layout.resize(width, max);
    }
}
pub(super) fn open_button(wide: bool) -> El {
    button(OPEN)
        .press_on_return()
        .size(CONTROL, CONTROL)
        .child(icon(OPEN_ICON, 16., SOFT))
        .on_press(show(wide, true))
}
pub(super) fn view(
    model: &Model,
    group: &Group,
    session: &Session,
    placement: Placement,
    frame: &super::Frame<'_>,
) -> El {
    match placement {
        Placement::Beside(span) => row().h_full().child(divider(span)).child(
            side(model, group, session, span.width, true, frame)
                .w(span.width)
                .min_w(span.width),
        ),
        Placement::Cover(width) => side(model, group, session, width, false, frame)
            .grow(1.)
            .min_w(0.),
        Placement::Closed { .. } => el().w(0.),
    }
}

fn side(
    model: &Model,
    group: &Group,
    session: &Session,
    width: f32,
    wide: bool,
    frame: &super::Frame<'_>,
) -> El {
    let tab = model.side.current();
    let bar = bar::view(model, tab, (width, wide), frame);
    let aside = frame.aside.and_then(|aside| aside.shown.as_ref());
    let terminal = tab == Some(SideTab::Terminal);
    let body = if let Some((_, view)) = aside.filter(|_| model.side.shows_extension) {
        view()
    } else if terminal {
        if let Some(index) = model.split_index(session) {
            super::terminal::view(&model.split.terminal, Some(&session.panes[index]))
        } else if let Some(index) = model.shell(session) {
            super::terminal::view(&model.terminal, Some(&session.panes[index]))
        } else {
            frame
                .terminal_offer
                .and_then(|render| render())
                .unwrap_or_else(|| super::terminal::view(&model.terminal, None))
        }
        .key(if model.split_index(session).is_some() {
            "split-content"
        } else {
            "terminal-content"
        })
    } else if tab == Some(SideTab::Context) {
        model.side.context.as_ref().map_or_else(
            || super::context::view(&super::context::Inspector::default(), frame, width),
            |context| super::context::view(context, frame, width),
        )
    } else if tab == Some(SideTab::Agents) {
        rune::col().key("agents-content").grow(1.).min_h(0.).child(
            frame
                .agents
                .map_or_else(|| super::empty("No subagents yet"), |render| render(width)),
        )
    } else if tab == Some(SideTab::Artifacts) {
        frame
            .artifacts
            .map_or_else(|| super::empty("No artifacts yet"), |render| render())
    } else if tab == Some(SideTab::Files) {
        frame.files.map_or_else(
            || super::empty("Project files unavailable"),
            |render| render(width),
        )
    } else if tab.is_none() {
        bar::launcher(model, session, frame).key("side-launcher")
    } else {
        let review = group.reviews.iter().find(|r| r.session == session.id);
        changes::view(
            &model.changes,
            review.and_then(|r| r.changes.as_ref()),
            review.map_or(&[], |r| r.comments.as_slice()),
            width,
        )
        .key("changes-content")
        .on_mount(|s: &mut App, _: &mut Tx| s.home.changes_views += 1)
        .on_unmount(|s: &mut App, _: &mut Tx| {
            s.home.changes_views = s.home.changes_views.saturating_sub(1);
        })
    };
    let panel = panel()
        .key("session-side")
        .child(bar.key("session-tools-header"))
        .children(
            terminal
                .then(|| bar::shells(model, session, frame))
                .flatten(),
        )
        .child(body);
    let panel = if model.side.adding {
        panel.child(bar::menu(model, session, frame))
    } else {
        panel
    };
    if tab == Some(SideTab::Changes) {
        if let Some(control) = frame.mark.and_then(|render| render()) {
            return panel.child(control);
        }
    }
    panel
}

#[cfg(test)]
mod tests;
