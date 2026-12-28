use super::lifecycle::{slot_key, Slot};
use super::titlebar::ItemId;
use super::{in_background, Effect, Host, Message, SlotKey, NOT_CONNECTED};
use crate::features::extension_view::{SlideInput, View};
use futures::executor::block_on;
use krad_extensions::api::manifest::{ExtensionManifest, TitlebarAction, ViewZone};
use krad_extensions::api::protocol::{
    OpenViewParams, PatchViewParams, RenderView, ViewClosed, ViewEventNotification,
    ViewEventParams, ViewRef,
};
use krad_extensions::api::view::{bounded, Node, Patch, ViewEvent};
use krad_extensions::api::{NodeKey, TitlebarItemId, ViewId};
use krad_extensions::program::ProgramConnection;
use std::time::{Duration, Instant};

const MAX_WAITING_PATCHES: usize = 256;
const NO_SUCH_VIEW: &str = "the extension declares no such view";
const NO_BUTTON: &str = "the view has no titlebar button on screen";
const ZONE_NOT_OFFERED: &str = "this version of the app shows only popover views";
const STOPPED: &str = "The extension stopped.";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct PopoverId(u64);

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

pub(super) struct Popover {
    id: PopoverId,
    key: SlotKey,
    item: TitlebarItemId,
    view: ViewRef,
    title: String,
    body: Body,
}

pub(crate) struct ShownPopover<'a> {
    pub(crate) button: String,
    pub(crate) title: &'a str,
    pub(crate) content: Content<'a>,
}

impl Popover {
    pub(super) fn is_of(&self, item: &ItemId) -> bool {
        self.key.extension == item.extension && self.item == item.item
    }
}

fn delivered(outcome: Result<(), krad_extensions::program::ProgramError>) {
    if let Err(error) = outcome {
        tracing::debug!(%error, "extension view message not delivered");
    }
}

impl Host {
    pub(crate) fn popover(&self) -> Option<ShownPopover<'_>> {
        let open = self.popover.as_ref()?;
        Some(ShownPopover {
            button: super::titlebar::button_key(&open.key.extension, &open.item),
            title: &open.title,
            content: match &open.body {
                Body::Loading(_) => Content::Loading,
                Body::Shown(view) => Content::Shown(view),
                Body::Failed(problem) => Content::Failed(problem),
            },
        })
    }

    fn anchor(
        &self,
        manifest: &ExtensionManifest,
        key: &SlotKey,
        view: &ViewId,
    ) -> Option<TitlebarItemId> {
        let is_on_screen =
            slot_key(manifest, self.world.active.as_ref()).is_some_and(|active| active == *key);
        let mut items = manifest.contributes.titlebar_items.iter();
        items
            .find(|item| {
                matches!(&item.action, TitlebarAction::View(opened) if opened == view)
                    && !self.titlebar.is_hidden(key, &item.id)
            })
            .filter(|_| is_on_screen)
            .map(|item| item.id.clone())
    }

    pub(super) fn open_view(
        &mut self,
        key: &SlotKey,
        params: OpenViewParams,
    ) -> Result<(), &'static str> {
        let OpenViewParams { view, title } = params;
        let manifest = self.manifest(&key.extension).ok_or(NO_SUCH_VIEW)?;
        let mut views = manifest.contributes.views.iter();
        let declared = views
            .find(|declared| declared.id == view.view)
            .ok_or(NO_SUCH_VIEW)?;
        if declared.zone != ViewZone::Popover {
            return Err(ZONE_NOT_OFFERED);
        }
        let item = self.anchor(manifest, key, &view.view).ok_or(NO_BUTTON)?;
        let title = title.unwrap_or_else(|| declared.title.clone());
        if self
            .popover
            .as_ref()
            .is_some_and(|open| open.key == *key && open.view == view)
        {
            return Ok(());
        }
        self.close_popover();
        self.last_popover = PopoverId(self.last_popover.0.wrapping_add(1));
        self.popover = Some(Popover {
            id: self.last_popover,
            key: key.clone(),
            item,
            view,
            title,
            body: Body::Loading(Vec::new()),
        });
        self.effects.push(Effect::ViewOpened);
        self.start_view(key);
        Ok(())
    }

    fn start_view(&mut self, key: &SlotKey) {
        if !self.can_run(key) {
            return self.fail_view(key, NOT_CONNECTED);
        }
        self.wanted.insert(key.clone());
        match self.slots.get(key) {
            Some(Slot::Running { .. }) => self.render_view(key),
            Some(slot) => {
                if let Some(problem) = slot.problem() {
                    self.fail_view(key, &problem);
                }
            }
            None => {
                self.slots.insert(key.clone(), Slot::Waiting(Vec::new()));
            }
        }
    }

    pub(super) fn render_view(&mut self, key: &SlotKey) {
        let Some(connection) = self.connection(key).cloned() else {
            return;
        };
        let Some(open) = self.popover.as_mut().filter(|open| open.key == *key) else {
            return;
        };
        open.body = Body::Loading(Vec::new());
        let (id, view) = (open.id, open.view.clone());
        let post = self.post.clone();
        in_background(move || {
            let result = rendered(&connection, &view);
            post.send(Message::Rendered { id, result });
        });
    }

    pub(super) fn show_view(
        &mut self,
        id: PopoverId,
        result: Result<Box<Node>, String>,
        now: Instant,
    ) {
        let Some(key) = self
            .popover
            .as_ref()
            .filter(|open| open.id == id)
            .map(|open| open.key.clone())
        else {
            return;
        };
        let folder = self.folder(&key.extension).unwrap_or_default();
        let Some(open) = &mut self.popover else {
            return;
        };
        let Body::Loading(patches) = &mut open.body else {
            return;
        };
        let patches = std::mem::take(patches);
        open.body = match result {
            Ok(root) => {
                let mut view = View::new(*root, folder, now);
                view.apply(patches, now);
                Body::Shown(Box::new(view))
            }
            Err(problem) => Body::Failed(problem),
        };
    }

    pub(super) fn fail_view(&mut self, key: &SlotKey, problem: &str) {
        if let Some(open) = self.popover.as_mut().filter(|open| open.key == *key) {
            open.body = Body::Failed(problem.to_owned());
        }
    }

    pub(super) fn view_lost(&mut self, key: &SlotKey) {
        self.fail_view(key, STOPPED);
    }

    pub(super) fn patch_view(&mut self, key: &SlotKey, params: PatchViewParams, now: Instant) {
        let PatchViewParams { view, patches } = params;
        let Some(open) = self
            .popover
            .as_mut()
            .filter(|open| open.key == *key && open.view == view)
        else {
            return;
        };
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

    pub(super) fn close_view(&mut self, key: &SlotKey, view: &ViewRef) {
        if self
            .popover
            .as_ref()
            .is_some_and(|open| open.key == *key && open.view == *view)
        {
            self.close_popover();
        }
    }

    pub(crate) fn close_popover(&mut self) {
        let Some(open) = self.popover.take() else {
            return;
        };
        if let Some(Slot::Running { program, .. }) = self.slots.get(&open.key) {
            delivered(program.connection.notify::<ViewClosed>(&open.view));
        }
    }

    pub(super) fn drop_unanchored_popover(&mut self) -> bool {
        let is_anchored = self.popover.as_ref().is_none_or(|open| {
            self.manifest(&open.key.extension)
                .and_then(|manifest| self.anchor(manifest, &open.key, &open.view.view))
                .is_some()
        });
        if !is_anchored {
            self.close_popover();
        }
        !is_anchored
    }

    fn shown_view(&mut self) -> Option<&mut View> {
        match &mut self.popover.as_mut()?.body {
            Body::Shown(view) => Some(view),
            Body::Loading(_) | Body::Failed(_) => None,
        }
    }

    pub(super) fn advance_view(&mut self, now: Instant) {
        if let Some(view) = self.shown_view() {
            view.advance(now);
        }
    }

    pub(super) fn view_step(&self, now: Instant) -> Option<Duration> {
        match &self.popover.as_ref()?.body {
            Body::Shown(view) => view.next_step(now),
            Body::Loading(_) | Body::Failed(_) => None,
        }
    }

    pub(crate) fn slide(&mut self, node: &NodeKey, input: SlideInput, now: Instant) {
        let event = self
            .shown_view()
            .and_then(|view| view.slide(node, input, now));
        if let Some(event) = event {
            self.send_view_event(event);
        }
    }

    pub(crate) fn send_view_event(&self, event: ViewEvent) {
        let Some(open) = &self.popover else {
            return;
        };
        if let Some(connection) = self.connection(&open.key) {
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
    pub(crate) fn sample_view(&mut self, root: Node) {
        let sampled = self.manifests().find_map(|manifest| {
            let mut items = manifest.contributes.titlebar_items.iter();
            items.find_map(|item| match &item.action {
                TitlebarAction::View(view) => {
                    Some((manifest.id.clone(), item.id.clone(), view.clone()))
                }
                TitlebarAction::Command(_) => None,
            })
        });
        let Some((extension, item, view)) = sampled else {
            return;
        };
        let folder = std::path::PathBuf::new();
        self.popover = Some(Popover {
            id: self.last_popover,
            key: SlotKey {
                extension,
                environment: None,
            },
            item,
            view: ViewRef {
                view,
                instance: None,
            },
            title: String::new(),
            body: Body::Shown(Box::new(View::new(root, folder, Instant::now()))),
        });
    }
}
