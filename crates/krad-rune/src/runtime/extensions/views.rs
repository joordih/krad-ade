mod popover;
mod zones;

pub(crate) use zones::{DockItem, TabPlace};

use super::lifecycle::Slot;
use super::{in_background, Host, Message, SlotKey, NOT_CONNECTED};
use crate::features::extension_view::{OpenId, RowsWanted, ShownMenu, SlideInput, View, ViewInput};
use futures::executor::block_on;
use krad_domain::{EnvironmentName, TerminalId};
#[cfg(debug_assertions)]
use krad_extensions::api::manifest::TitlebarAction;
use krad_extensions::api::manifest::{ExtensionManifest, ViewContribution, ViewZone};
use krad_extensions::api::protocol::{
    OpenViewParams, PatchViewParams, RenderView, Rows, RowsParams, RowsResult, ViewClosed,
    ViewEventNotification, ViewEventParams, ViewRef,
};
use krad_extensions::api::view::{bounded, Node, Patch, ViewEvent};
use krad_extensions::api::{NodeKey, TitlebarItemId, ViewId};
use krad_extensions::program::ProgramConnection;
use rune::{SecretInput, TextEdit};
use std::collections::HashMap;
use std::ops::Range;
use std::time::{Duration, Instant};

use crate::features::extension_view::Slot as FieldSlot;

const MAX_WAITING_PATCHES: usize = 256;
const MAX_VIEWS_PER_EXTENSION: usize = 64;
const NO_SUCH_VIEW: &str = "the extension declares no such view";
const NO_WORKSPACE: &str = "no workspace is on screen";
const TOO_MANY_VIEWS: &str = "the extension has too many views open";
const STOPPED: &str = "The extension stopped.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Dock {
    Sidebar,
    SidePanel,
    Utilities,
}

impl Dock {
    pub(crate) const fn zone(self) -> ViewZone {
        match self {
            Self::Sidebar => ViewZone::Sidebar,
            Self::SidePanel => ViewZone::SidePanel,
            Self::Utilities => ViewZone::Utilities,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Spot {
    Popover(TitlebarItemId),
    Docked(Dock, EnvironmentName),
    Tab(EnvironmentName, TerminalId),
}

enum Body {
    Loading(Vec<Patch>),
    Shown(Box<View>),
    Failed(String),
}

pub(crate) enum Content<'a> {
    Loading,
    Shown(&'a View),
    Failed(&'a str),
}

pub(super) struct OpenView {
    id: OpenId,
    key: SlotKey,
    spot: Spot,
    view: ViewRef,
    title: String,
    body: Body,
}

impl OpenView {
    const fn content(&self) -> Content<'_> {
        match &self.body {
            Body::Loading(_) => Content::Loading,
            Body::Shown(view) => Content::Shown(view),
            Body::Failed(problem) => Content::Failed(problem.as_str()),
        }
    }

    const fn shown(&self) -> Option<&View> {
        match &self.body {
            Body::Shown(view) => Some(view),
            Body::Loading(_) | Body::Failed(_) => None,
        }
    }

    const fn shown_mut(&mut self) -> Option<&mut View> {
        match &mut self.body {
            Body::Shown(view) => Some(view),
            Body::Loading(_) | Body::Failed(_) => None,
        }
    }
}

#[derive(Default)]
pub(super) struct Views {
    open: Vec<OpenView>,
    last: OpenId,
    docked: HashMap<(Dock, EnvironmentName), OpenId>,
    is_restored: bool,
}

impl Views {
    fn get(&self, id: OpenId) -> Option<&OpenView> {
        self.open.iter().find(|open| open.id == id)
    }

    fn get_mut(&mut self, id: OpenId) -> Option<&mut OpenView> {
        self.open.iter_mut().find(|open| open.id == id)
    }

    fn at(&self, spot: &Spot) -> Option<&OpenView> {
        self.open.iter().find(|open| open.spot == *spot)
    }

    pub(super) fn clear(&mut self) {
        self.open.clear();
        self.docked.clear();
    }
}

fn delivered(outcome: Result<(), krad_extensions::program::ProgramError>) {
    if let Err(error) = outcome {
        tracing::debug!(%error, "extension view message not delivered");
    }
}

fn declared<'a>(manifest: &'a ExtensionManifest, view: &ViewId) -> Option<&'a ViewContribution> {
    let mut views = manifest.contributes.views.iter();
    views.find(|declared| declared.id == *view)
}

impl Host {
    pub(super) fn open_view(
        &mut self,
        key: &SlotKey,
        params: OpenViewParams,
    ) -> Result<(), &'static str> {
        let OpenViewParams { view, title } = params;
        let manifest = self.manifest(&key.extension).ok_or(NO_SUCH_VIEW)?;
        let declared = declared(manifest, &view.view).ok_or(NO_SUCH_VIEW)?;
        let zone = declared.zone;
        let title = title.unwrap_or_else(|| declared.title.clone());
        let place = || {
            let own = key
                .environment
                .clone()
                .or_else(|| self.world.active.clone());
            own.ok_or(NO_WORKSPACE)
        };
        match zone {
            ViewZone::Popover => {
                let item = self.anchor(manifest, key, &view.view);
                self.open_popover(key, view, title, item)
            }
            ViewZone::Sidebar => self.open_docked(key, view, title, (Dock::Sidebar, place()?)),
            ViewZone::SidePanel => self.open_docked(key, view, title, (Dock::SidePanel, place()?)),
            ViewZone::Utilities => self.open_docked(key, view, title, (Dock::Utilities, place()?)),
            ViewZone::FileTab => {
                self.open_in_tab(key, &view, title, place()?);
                Ok(())
            }
        }
    }

    fn insert_view(
        &mut self,
        key: &SlotKey,
        view: ViewRef,
        title: String,
        spot: Spot,
    ) -> Result<OpenId, &'static str> {
        let own = self.views.open.iter().filter(|open| open.key == *key);
        if own.count() >= MAX_VIEWS_PER_EXTENSION {
            return Err(TOO_MANY_VIEWS);
        }
        let id = self.views.last.next();
        self.views.last = id;
        self.views.open.push(OpenView {
            id,
            key: key.clone(),
            spot,
            view,
            title,
            body: Body::Loading(Vec::new()),
        });
        self.start_view(id, key);
        Ok(id)
    }

    fn start_view(&mut self, id: OpenId, key: &SlotKey) {
        self.wanted.insert(key.clone());
        if !self.can_run(key) {
            return self.fail(id, NOT_CONNECTED);
        }
        match self.slots.get(key) {
            Some(Slot::Running { .. }) => self.render(id),
            Some(slot) => {
                if let Some(problem) = slot.problem() {
                    self.fail(id, &problem);
                }
            }
            None => {
                self.slots.insert(key.clone(), Slot::Waiting(Vec::new()));
            }
        }
    }

    fn views_of(&self, key: &SlotKey) -> Vec<OpenId> {
        let open = self.views.open.iter();
        open.filter(|open| open.key == *key)
            .map(|open| open.id)
            .collect()
    }

    pub(super) fn render_views(&mut self, key: &SlotKey) {
        for id in self.views_of(key) {
            self.render(id);
        }
    }

    fn render(&mut self, id: OpenId) {
        let Some(open) = self.views.get_mut(id) else {
            return;
        };
        let view = open.view.clone();
        let Some(connection) = self
            .slots
            .get(&open.key)
            .and_then(Slot::connection)
            .cloned()
        else {
            return;
        };
        open.body = Body::Loading(Vec::new());
        let post = self.post.clone();
        in_background(move || {
            let result = rendered(&connection, &view);
            post.send(Message::Rendered { id, result });
        });
    }

    pub(super) fn show_view(
        &mut self,
        id: OpenId,
        result: Result<Box<Node>, String>,
        now: Instant,
    ) {
        let Some(open) = self.views.get(id) else {
            return;
        };
        let folder = self.folder(&open.key.extension).unwrap_or_default();
        let Some(open) = self.views.get_mut(id) else {
            return;
        };
        let Body::Loading(patches) = &mut open.body else {
            return;
        };
        let patches = std::mem::take(patches);
        open.body = match result {
            Ok(root) => {
                let mut view = View::new(id, *root, folder, now);
                view.apply(patches, now);
                Body::Shown(Box::new(view))
            }
            Err(problem) => Body::Failed(problem),
        };
    }

    fn fail(&mut self, id: OpenId, problem: &str) {
        if let Some(open) = self.views.get_mut(id) {
            open.body = Body::Failed(problem.to_owned());
        }
    }

    pub(super) fn fail_views(&mut self, key: &SlotKey, problem: &str) {
        for id in self.views_of(key) {
            self.fail(id, problem);
        }
    }

    pub(super) fn views_lost(&mut self, key: &SlotKey) {
        self.fail_views(key, STOPPED);
    }

    pub(super) fn patch_view(&mut self, key: &SlotKey, params: &PatchViewParams, now: Instant) {
        let views = self.views.open.iter_mut();
        for open in views.filter(|open| open.key == *key && open.view == params.view) {
            let patches = params.patches.clone();
            match &mut open.body {
                Body::Loading(waiting) => {
                    if waiting.len() + patches.len() <= MAX_WAITING_PATCHES {
                        waiting.extend(patches);
                    }
                }
                Body::Shown(shown) => shown.apply(patches, now),
                Body::Failed(_) => {}
            }
        }
    }

    pub(super) fn close_view(&mut self, key: &SlotKey, view: &ViewRef) {
        let open = self.views.open.iter();
        let closing: Vec<(OpenId, Spot)> = open
            .filter(|open| open.key == *key && open.view == *view)
            .map(|open| (open.id, open.spot.clone()))
            .collect();
        for (id, spot) in closing {
            match spot {
                Spot::Tab(environment, terminal) => self.close_tab(environment, terminal),
                Spot::Popover(_) | Spot::Docked(..) => self.drop_view(id),
            }
        }
    }

    fn drop_view(&mut self, id: OpenId) {
        let Some(at) = self.views.open.iter().position(|open| open.id == id) else {
            return;
        };
        let open = self.views.open.remove(at);
        if let Some(Slot::Running { program, .. }) = self.slots.get(&open.key) {
            delivered(program.connection.notify::<ViewClosed>(&open.view));
        }
        if let Spot::Docked(dock, environment) = open.spot {
            if self.views.docked.get(&(dock, environment.clone())) == Some(&id) {
                self.undock(dock, &environment);
            }
        }
    }

    pub(super) fn settle_views(&mut self) -> bool {
        let is_unanchored = self.drop_unanchored_popover();
        is_unanchored | self.drop_orphans() | self.adopt_tabs() | self.restore_docked()
    }

    pub(super) fn advance_views(&mut self, now: Instant) {
        for view in self.views.open.iter_mut().filter_map(OpenView::shown_mut) {
            view.advance(now);
        }
        let ids: Vec<OpenId> = self.views.open.iter().map(|open| open.id).collect();
        for id in ids {
            self.ask_rows(id);
        }
    }

    pub(super) fn view_step(&self, now: Instant) -> Option<Duration> {
        let shown = self.views.open.iter().filter_map(OpenView::shown);
        shown.filter_map(|view| view.next_step(now)).min()
    }

    fn ask_rows(&mut self, id: OpenId) {
        let Some(open) = self.views.get_mut(id) else {
            return;
        };
        let Some(connection) = self.slots.get(&open.key).and_then(Slot::connection) else {
            return;
        };
        let reference = open.view.clone();
        let Some(view) = open.shown_mut() else {
            return;
        };
        for wanted in view.wanted_rows() {
            let connection = connection.clone();
            let post = self.post.clone();
            let params = RowsParams {
                view: reference.clone(),
                node: wanted.node.clone(),
                start: wanted.rows.start,
                end: wanted.rows.end,
            };
            in_background(move || {
                let result = block_on(connection.request::<Rows>(&params));
                let result = result
                    .inspect_err(|error| tracing::debug!(%error, "extension rows not read"))
                    .ok();
                post.send(Message::Rows { id, wanted, result });
            });
        }
    }

    pub(super) fn show_rows(
        &mut self,
        id: OpenId,
        wanted: &RowsWanted,
        result: Option<RowsResult>,
        now: Instant,
    ) {
        if let Some(view) = self.views.get_mut(id).and_then(OpenView::shown_mut) {
            view.keep_rows(wanted, result, now);
        }
    }

    pub(crate) fn view(&self, id: OpenId) -> Option<&View> {
        self.views.get(id)?.shown()
    }

    pub(crate) fn item_menu(&self) -> Option<ShownMenu<'_>> {
        let mut shown = self.views.open.iter().filter_map(OpenView::shown);
        shown.find_map(View::menu)
    }

    fn view_mut(&mut self, id: OpenId) -> Option<&mut View> {
        self.views.get_mut(id)?.shown_mut()
    }

    pub(crate) fn slide(&mut self, id: OpenId, node: &NodeKey, input: SlideInput, now: Instant) {
        let event = self
            .view_mut(id)
            .and_then(|view| view.slide(node, input, now));
        self.send_view_events(id, event);
    }

    pub(crate) fn take_input(&mut self, id: OpenId, input: ViewInput) {
        let event = self.view_mut(id).and_then(|view| view.take(input));
        self.send_view_events(id, event);
    }

    pub(crate) fn typed(&mut self, id: OpenId) {
        let events = self.view_mut(id).map_or_else(Vec::new, View::typed);
        self.send_view_events(id, events);
    }

    pub(crate) fn look_at_rows(&mut self, id: OpenId, node: &NodeKey, on_screen: Range<u32>) {
        if let Some(view) = self.view_mut(id) {
            view.look_at(node, on_screen);
        }
        self.ask_rows(id);
    }

    pub(crate) fn text_field(&mut self, id: OpenId, slot: &FieldSlot) -> Option<&mut TextEdit> {
        self.view_mut(id)?.text_field(slot)
    }

    pub(crate) fn secret_field(
        &mut self,
        id: OpenId,
        slot: &FieldSlot,
    ) -> Option<&mut SecretInput> {
        self.view_mut(id)?.secret_field(slot)
    }

    fn send_view_events(&self, id: OpenId, events: impl IntoIterator<Item = ViewEvent>) {
        let Some(open) = self.views.get(id) else {
            return;
        };
        let Some(connection) = self.connection(&open.key) else {
            return;
        };
        for event in events {
            let view = open.view.clone();
            let params = ViewEventParams { view, event };
            delivered(connection.notify::<ViewEventNotification>(&params));
        }
    }
}

fn rendered(connection: &ProgramConnection, view: &ViewRef) -> Result<Box<Node>, String> {
    let mut root =
        block_on(connection.request::<RenderView>(view)).map_err(|error| error.to_string())?;
    bounded(&mut root).map_err(|error| error.to_string())?;
    Ok(Box::new(root))
}

#[cfg(debug_assertions)]
impl Host {
    fn sampled(&self, environment: &EnvironmentName) -> Option<(SlotKey, Spot, ViewId, String)> {
        self.manifests().find_map(|manifest| {
            let view = manifest.contributes.views.first()?;
            let key = SlotKey {
                extension: manifest.id.clone(),
                environment: None,
            };
            let spot = if view.zone == ViewZone::Popover {
                let mut items = manifest.contributes.titlebar_items.iter();
                Spot::Popover(items.find_map(|item| match &item.action {
                    TitlebarAction::View(opened) if *opened == view.id => Some(item.id.clone()),
                    _ => None,
                })?)
            } else {
                let docks = [Dock::Sidebar, Dock::SidePanel, Dock::Utilities];
                let mut docks = docks.into_iter();
                let dock = docks.find(|dock| dock.zone() == view.zone)?;
                Spot::Docked(dock, environment.clone())
            };
            Some((key, spot, view.id.clone(), view.title.clone()))
        })
    }

    pub(crate) fn sample_view(&mut self, root: Node, rows: Option<&RowsResult>) {
        let environment = self
            .world
            .active
            .get_or_insert_with(|| EnvironmentName::new(String::new()))
            .clone();
        let Some((key, spot, view, title)) = self.sampled(&environment) else {
            return;
        };
        let id = self.views.last.next();
        self.views.last = id;
        if let Spot::Docked(dock, _) = spot {
            self.views.docked.insert((dock, environment), id);
        }
        let now = Instant::now();
        let mut shown = View::new(id, root, std::path::PathBuf::new(), now);
        for wanted in shown.wanted_rows() {
            shown.keep_rows(&wanted, rows.cloned(), now);
        }
        self.views.open.push(OpenView {
            id,
            key,
            spot,
            view: ViewRef {
                view,
                instance: None,
            },
            title,
            body: Body::Shown(Box::new(shown)),
        });
    }
}
