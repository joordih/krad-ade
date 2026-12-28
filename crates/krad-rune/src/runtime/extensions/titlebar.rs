use super::lifecycle::slot_key;
use super::{Host, SlotKey};
use krad_domain::ExtensionId;
use krad_extensions::api::manifest::{TitlebarAction, TitlebarSide};
use krad_extensions::api::protocol::{OpenViewParams, SetTitlebarItemParams, ViewRef};
use krad_extensions::api::{Icon, QualifiedCommand, TitlebarItemId};
use std::collections::HashMap;

const NO_SUCH_BUTTON: &str = "no enabled extension declares that button";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ButtonState {
    icon: Option<Icon>,
    title: Option<String>,
    is_active: bool,
    is_hidden: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ItemId {
    pub(crate) extension: ExtensionId,
    pub(crate) item: TitlebarItemId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Button {
    pub(crate) key: String,
    pub(crate) icon: Icon,
    pub(crate) title: String,
    pub(crate) is_active: bool,
    pub(crate) is_open: bool,
    pub(crate) id: ItemId,
}

#[derive(Default)]
pub(super) struct Titlebar {
    states: HashMap<(SlotKey, TitlebarItemId), ButtonState>,
}

pub(super) fn button_key(extension: &ExtensionId, item: &TitlebarItemId) -> String {
    format!("extension-{extension}-{item}")
}

impl Titlebar {
    pub(super) fn is_hidden(&self, key: &SlotKey, item: &TitlebarItemId) -> bool {
        self.states
            .get(&(key.clone(), item.clone()))
            .is_some_and(|state| state.is_hidden)
    }

    pub(super) fn apply(&mut self, key: &SlotKey, params: SetTitlebarItemParams) {
        let state = self.states.entry((key.clone(), params.item)).or_default();
        state.icon = params.icon.or(state.icon);
        state.title = params.title.or_else(|| state.title.take());
        state.is_active = params.active.unwrap_or(state.is_active);
        state.is_hidden = params.hidden.unwrap_or(state.is_hidden);
    }

    pub(super) fn forget(&mut self, key: &SlotKey) {
        self.states.retain(|(owner, _), _| owner != key);
    }
}

impl Host {
    pub(crate) fn buttons(&self, side: TitlebarSide) -> Vec<Button> {
        let mut buttons = Vec::new();
        for manifest in self.manifests() {
            let Some(key) = slot_key(manifest, self.world.active.as_ref()) else {
                continue;
            };
            let items = manifest.contributes.titlebar_items.iter();
            for item in items.filter(|item| item.side == side) {
                let state = self
                    .titlebar
                    .states
                    .get(&(key.clone(), item.id.clone()))
                    .cloned()
                    .unwrap_or_default();
                if state.is_hidden {
                    continue;
                }
                let id = ItemId {
                    extension: manifest.id.clone(),
                    item: item.id.clone(),
                };
                buttons.push(Button {
                    key: button_key(&manifest.id, &item.id),
                    icon: state.icon.unwrap_or(item.icon),
                    title: state.title.unwrap_or_else(|| item.title.clone()),
                    is_active: state.is_active,
                    is_open: self.popover.as_ref().is_some_and(|open| open.is_of(&id)),
                    id,
                });
            }
        }
        buttons
    }

    pub(crate) fn press(&mut self, pressed: &ItemId) -> Result<(), &'static str> {
        let is_open = self
            .popover
            .as_ref()
            .is_some_and(|open| open.is_of(pressed));
        self.close_popover();
        if is_open {
            return Ok(());
        }
        let manifest = self.manifest(&pressed.extension).ok_or(NO_SUCH_BUTTON)?;
        let mut items = manifest.contributes.titlebar_items.iter();
        let item = items
            .find(|item| item.id == pressed.item)
            .ok_or(NO_SUCH_BUTTON)?;
        match item.action.clone() {
            TitlebarAction::Command(command) => {
                let extension = pressed.extension.clone();
                self.run_command(QualifiedCommand { extension, command }, None)
            }
            TitlebarAction::View(view) => {
                let key = slot_key(manifest, self.world.active.as_ref()).ok_or(NO_SUCH_BUTTON)?;
                let view = ViewRef {
                    view,
                    instance: None,
                };
                self.open_view(&key, OpenViewParams { view, title: None })
            }
        }
    }
}
