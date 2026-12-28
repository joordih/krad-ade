use super::super::lifecycle::slot_key;
use super::super::titlebar::{button_key, ItemId};
use super::super::{Effect, Host, SlotKey};
use super::{Content, OpenView, Spot};
use krad_extensions::api::manifest::{ExtensionManifest, TitlebarAction};
use krad_extensions::api::protocol::ViewRef;
use krad_extensions::api::{TitlebarItemId, ViewId};

const NO_BUTTON: &str = "the view has no titlebar button on screen";

pub(crate) struct ShownPopover<'a> {
    pub(crate) button: String,
    pub(crate) title: &'a str,
    pub(crate) content: Content<'a>,
}

impl Host {
    fn open_popover_view(&self) -> Option<(&OpenView, &TitlebarItemId)> {
        self.views.open.iter().find_map(|open| match &open.spot {
            Spot::Popover(item) => Some((open, item)),
            Spot::Docked(..) | Spot::Tab(..) => None,
        })
    }

    pub(crate) fn popover(&self) -> Option<ShownPopover<'_>> {
        let (open, item) = self.open_popover_view()?;
        Some(ShownPopover {
            button: button_key(&open.key.extension, item),
            title: &open.title,
            content: open.content(),
        })
    }

    #[cfg(test)]
    pub(crate) fn shown_popover(&self) -> Option<crate::features::extension_view::OpenId> {
        Some(self.open_popover_view()?.0.id)
    }

    pub(in super::super) fn is_popover_of(&self, id: &ItemId) -> bool {
        let open = self.open_popover_view();
        open.is_some_and(|(open, item)| open.key.extension == id.extension && *item == id.item)
    }

    pub(super) fn anchor(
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

    pub(super) fn open_popover(
        &mut self,
        key: &SlotKey,
        view: ViewRef,
        title: String,
        item: Option<TitlebarItemId>,
    ) -> Result<(), &'static str> {
        let item = item.ok_or(NO_BUTTON)?;
        let open = self.open_popover_view();
        if open.is_some_and(|(open, _)| open.key == *key && open.view == view) {
            return Ok(());
        }
        self.close_popover();
        self.insert_view(key, view, title, Spot::Popover(item))?;
        self.effects.push(Effect::ViewOpened);
        Ok(())
    }

    pub(crate) fn close_popover(&mut self) {
        if let Some(id) = self.open_popover_view().map(|(open, _)| open.id) {
            self.drop_view(id);
        }
    }

    pub(super) fn drop_unanchored_popover(&mut self) -> bool {
        let is_anchored = self.open_popover_view().is_none_or(|(open, _)| {
            self.manifest(&open.key.extension)
                .and_then(|manifest| self.anchor(manifest, &open.key, &open.view.view))
                .is_some()
        });
        if !is_anchored {
            self.close_popover();
        }
        !is_anchored
    }
}
