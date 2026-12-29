use super::super::lifecycle::slot_key;
use super::super::{Effect, Host, SlotKey};
use super::{declared, Content, Dock, Spot};
use crate::features::extension_view::OpenId;
use krad_domain::{EnvironmentName, ExtensionId, ExtensionTab, ShownExtensionViews, TerminalId};
use krad_extensions::api::manifest::ViewZone;
use krad_extensions::api::protocol::{OpenViewParams, ViewRef};
use krad_extensions::api::{Icon, ViewId};

const NO_SUCH_ITEM: &str = "no enabled extension declares that view";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TabPlace {
    pub(crate) terminal: TerminalId,
    pub(crate) tab: ExtensionTab,
    pub(crate) title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DockItem {
    pub(crate) extension: ExtensionId,
    pub(crate) view: ViewId,
    pub(crate) title: String,
    pub(crate) icon: Icon,
    pub(crate) is_shown: bool,
}

fn tab_of(key: &SlotKey, view: &ViewRef) -> ExtensionTab {
    ExtensionTab {
        extension: key.extension.to_string(),
        view: view.view.to_string(),
        instance: view.instance.as_ref().map(ToString::to_string),
    }
}

fn reference(tab: &ExtensionTab) -> Option<(ExtensionId, ViewRef)> {
    let instance = match &tab.instance {
        Some(instance) => Some(instance.parse().ok()?),
        None => None,
    };
    let view = tab.view.parse().ok()?;
    Some((tab.extension.parse().ok()?, ViewRef { view, instance }))
}

impl Host {
    fn dock(
        &mut self,
        key: &SlotKey,
        view: ViewRef,
        title: String,
        (dock, environment): (Dock, EnvironmentName),
    ) -> Result<(), &'static str> {
        let spot = Spot::Docked(dock, environment.clone());
        let mut open = self.views.open.iter_mut();
        let known = open.find(|open| open.key == *key && open.view == view && open.spot == spot);
        let id = if let Some(open) = known {
            open.title = title;
            open.id
        } else {
            self.insert_view(key, view, title, spot)?
        };
        self.views.docked.insert((dock, environment.clone()), id);
        self.remember_views(&environment);
        Ok(())
    }

    pub(super) fn open_docked(
        &mut self,
        key: &SlotKey,
        view: ViewRef,
        title: String,
        (dock, environment): (Dock, EnvironmentName),
    ) -> Result<(), &'static str> {
        self.dock(key, view, title, (dock, environment.clone()))?;
        self.effects.push(Effect::ShowDocked(dock, environment));
        Ok(())
    }

    pub(super) fn open_in_tab(
        &mut self,
        key: &SlotKey,
        view: &ViewRef,
        title: String,
        environment: EnvironmentName,
    ) {
        let known = self.views.open.iter().find_map(|open| match &open.spot {
            Spot::Tab(place, terminal)
                if *place == environment && open.key == *key && open.view == *view =>
            {
                Some(*terminal)
            }
            _ => None,
        });
        self.effects.push(match known {
            Some(terminal) => Effect::ShowTab {
                environment,
                terminal,
            },
            None => Effect::OpenTab {
                environment,
                tab: tab_of(key, view),
                title,
            },
        });
    }

    pub(super) fn close_tab(&mut self, environment: EnvironmentName, terminal: TerminalId) {
        self.effects.push(Effect::CloseTab {
            environment,
            terminal,
        });
    }

    pub(super) fn drop_orphans(&mut self) -> bool {
        let is_kept = |spot: &Spot| match spot {
            Spot::Popover(_) => true,
            Spot::Docked(_, environment) => self.world.place(environment).is_some(),
            Spot::Tab(environment, terminal) => {
                let place = self.world.place(environment);
                place.is_some_and(|place| place.tabs.iter().any(|tab| tab.terminal == *terminal))
            }
        };
        let open = self.views.open.iter();
        let orphans: Vec<OpenId> = open
            .filter(|open| {
                let manifest = self.manifest(&open.key.extension);
                let is_declared =
                    manifest.is_some_and(|manifest| declared(manifest, &open.view.view).is_some());
                !is_declared || !is_kept(&open.spot)
            })
            .map(|open| open.id)
            .collect();
        for id in &orphans {
            self.drop_view(*id);
        }
        !orphans.is_empty()
    }

    fn declared_at(
        &self,
        tab: &ExtensionTab,
        zone: ViewZone,
    ) -> Option<(SlotKey, ViewRef, String)> {
        let (extension, view) = reference(tab)?;
        let manifest = self.manifest(&extension)?;
        let declared = declared(manifest, &view.view).filter(|declared| declared.zone == zone)?;
        let key = slot_key(manifest, self.world.active.as_ref())?;
        Some((key, view, declared.title.clone()))
    }

    pub(super) fn adopt_tabs(&mut self) -> bool {
        let Some(place) = self.world.active_place() else {
            return false;
        };
        let missing: Vec<_> = place
            .tabs
            .iter()
            .map(|tab| (tab, Spot::Tab(place.name.clone(), tab.terminal)))
            .filter(|(_, spot)| self.views.at(spot).is_none())
            .filter_map(|(tab, spot)| {
                let (key, view, _) = self.declared_at(&tab.tab, ViewZone::FileTab)?;
                Some((key, view, tab.title.clone(), spot))
            })
            .collect();
        let mut is_changed = false;
        for (key, view, title, spot) in missing {
            is_changed |= self.insert_view(&key, view, title, spot).is_ok();
        }
        is_changed
    }

    pub(super) fn restore_docked(&mut self) -> bool {
        if self.views.is_restored || self.records.is_empty() {
            return false;
        }
        let Some(place) = self.world.active_place() else {
            return false;
        };
        let shown = place.shown.clone();
        let environment = place.name.clone();
        self.views.is_restored = true;
        let aside = shown.side_panel;
        if let Some((key, view, title)) =
            aside.and_then(|tab| self.declared_at(&tab, ViewZone::SidePanel))
        {
            if let Err(reason) = self.dock(&key, view, title, (Dock::SidePanel, environment)) {
                tracing::debug!(reason, "extension view not restored");
            }
        }
        let Some((key, view, title)) = shown
            .sidebar
            .and_then(|tab| self.declared_at(&tab, ViewZone::Sidebar))
        else {
            return false;
        };
        let title = Some(title);
        self.open_view(&key, OpenViewParams { view, title }).is_ok()
    }

    fn remember_views(&mut self, environment: &EnvironmentName) {
        let shown_in = |dock: Dock| {
            let shown = self.views.docked.get(&(dock, environment.clone()));
            let open = self.views.get(*shown?)?;
            Some(tab_of(&open.key, &open.view))
        };
        let shown = ShownExtensionViews {
            sidebar: shown_in(Dock::Sidebar),
            side_panel: shown_in(Dock::SidePanel),
        };
        let environment = environment.clone();
        self.effects
            .push(Effect::RememberViews { environment, shown });
    }

    pub(super) fn undock(&mut self, dock: Dock, environment: &EnvironmentName) {
        let place = (dock, environment.clone());
        if self.views.docked.remove(&place).is_some() {
            self.remember_views(environment);
        }
    }

    pub(crate) fn hide_docked(&mut self, dock: Dock) {
        if let Some(active) = self.world.active.clone() {
            self.undock(dock, &active);
        }
    }

    pub(crate) fn dock_items(&self, dock: Dock) -> Vec<DockItem> {
        let shown = self.shown_in(dock).and_then(|id| self.views.get(id));
        let manifests = self
            .manifests()
            .filter(|manifest| slot_key(manifest, self.world.active.as_ref()).is_some());
        manifests
            .flat_map(|manifest| {
                let views = manifest.contributes.views.iter();
                let views = views.filter(|view| view.zone == dock.zone());
                views.map(|view| DockItem {
                    extension: manifest.id.clone(),
                    view: view.id.clone(),
                    title: view.title.clone(),
                    icon: view.icon.unwrap_or(Icon::Plug),
                    is_shown: shown.is_some_and(|open| {
                        open.key.extension == manifest.id && open.view.view == view.id
                    }),
                })
            })
            .collect()
    }

    pub(crate) fn press_item(
        &mut self,
        extension: &ExtensionId,
        view: &ViewId,
    ) -> Result<(), &'static str> {
        let manifest = self.manifest(extension).ok_or(NO_SUCH_ITEM)?;
        let key = slot_key(manifest, self.world.active.as_ref()).ok_or(NO_SUCH_ITEM)?;
        let view = ViewRef {
            view: view.clone(),
            instance: None,
        };
        self.open_view(&key, OpenViewParams { view, title: None })
    }

    pub(crate) fn is_on(&self, environment: Option<&EnvironmentName>) -> bool {
        environment.is_some() && self.world.active.as_ref() == environment
    }

    fn shown_in(&self, dock: Dock) -> Option<OpenId> {
        let active = self.world.active.clone()?;
        self.views.docked.get(&(dock, active)).copied()
    }

    pub(crate) fn docked_view(&self, dock: Dock) -> Option<(OpenId, &str, Content<'_>)> {
        let open = self.views.get(self.shown_in(dock)?)?;
        Some((open.id, &open.title, open.content()))
    }

    pub(crate) fn tab_view(&self, terminal: TerminalId) -> Option<(OpenId, Content<'_>)> {
        let active = self.world.active.clone()?;
        let open = self.views.at(&Spot::Tab(active, terminal))?;
        Some((open.id, open.content()))
    }
}
