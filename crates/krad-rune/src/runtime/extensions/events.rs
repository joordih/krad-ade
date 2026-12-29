use super::{wire, Effect, Host, SlotKey, World};
use krad_domain::{EnvironmentName, EventRecord, ExtensionId};
use krad_extensions::api::protocol::{
    AppEventKind, AppEventNotification, WorkspaceEvent, WorkspaceEventNotification,
};
use krad_extensions::api::ApiVersion;
use std::path::Path;

impl Host {
    pub(super) fn api_of(&self, id: &ExtensionId) -> Option<ApiVersion> {
        self.manifest(id).map(|manifest| manifest.api)
    }

    fn broadcast(
        &self,
        concerns: impl Fn(&SlotKey) -> bool,
        event: impl Fn(ApiVersion) -> Option<WorkspaceEvent>,
    ) {
        for (key, connection) in self.running().filter(|(key, _)| concerns(key)) {
            let Some(event) = self.api_of(&key.extension).and_then(&event) else {
                continue;
            };
            if let Err(error) = connection.notify::<WorkspaceEventNotification>(&event) {
                tracing::debug!(extension = %key.extension, %error, "workspace event not delivered");
            }
        }
    }

    pub(crate) fn file_saved(&self, path: &Path) {
        self.broadcast(
            |key| key.environment.is_none() || key.environment == self.world.active,
            |_| {
                Some(WorkspaceEvent::FileSaved {
                    path: path.to_owned(),
                })
            },
        );
    }

    pub(super) fn look_at(&mut self, world: World) -> bool {
        if self.world == world {
            return false;
        }
        let before = std::mem::replace(&mut self.world, world);
        self.announce_environments(&before);
        self.announce_groups(&before);
        if before.active_file != self.world.active_file {
            self.broadcast(
                |key| key.environment.is_none() || key.environment == self.world.active,
                |_| {
                    Some(WorkspaceEvent::ActiveFileChanged {
                        path: self.world.active_file.clone(),
                    })
                },
            );
        }
        let is_open = |name: &EnvironmentName| self.world.place(name).is_some();
        self.wanted
            .retain(|key| key.environment.as_ref().is_none_or(is_open));
        self.activate();
        true
    }

    fn announce_environments(&self, before: &World) {
        let is_concerned = |key: &SlotKey, name: &EnvironmentName| {
            key.environment.as_ref().is_none_or(|own| own == name)
        };
        let opened = self.world.places.iter();
        for place in opened.filter(|place| before.place(&place.name).is_none()) {
            self.broadcast(
                |key| is_concerned(key, &place.name),
                |api| {
                    wire::environment_info(place, api)
                        .map(|environment| WorkspaceEvent::EnvironmentOpened { environment })
                },
            );
        }
        let closed = before.places.iter();
        for place in closed.filter(|place| self.world.place(&place.name).is_none()) {
            self.broadcast(
                |key| is_concerned(key, &place.name),
                |api| {
                    wire::environment_info(place, api)
                        .map(|environment| WorkspaceEvent::EnvironmentClosed { environment })
                },
            );
        }
    }

    fn announce_groups(&self, before: &World) {
        let has_moved = before.active != self.world.active;
        for place in &self.world.places {
            let is_active = self.world.active.as_ref() == Some(&place.name);
            let has_changed = before
                .place(&place.name)
                .is_none_or(|known| known.groups != place.groups);
            if !(has_changed || is_active && has_moved) {
                continue;
            }
            self.broadcast(
                |key| match &key.environment {
                    Some(own) => has_changed && *own == place.name,
                    None => is_active,
                },
                |_| {
                    Some(WorkspaceEvent::GroupsChanged {
                        groups: place.groups.clone(),
                    })
                },
            );
        }
    }

    pub(super) fn sync_code_host_watch(&mut self) {
        let watches = self.subscriptions.values().flatten().any(|kind| {
            matches!(
                kind,
                AppEventKind::CiFailed | AppEventKind::CiPassed | AppEventKind::MergeRequestOpened
            )
        });
        if self.watches_code_hosts != watches {
            self.watches_code_hosts = watches;
            self.effects.push(Effect::WatchCodeHosts(watches));
        }
    }

    pub(super) fn announce_app_event(&self, record: &EventRecord) {
        let Some(params) = wire::app_event(record) else {
            return;
        };
        let kind = params.event.kind();
        for (key, connection) in self.running() {
            let is_concerned = key
                .environment
                .as_ref()
                .is_none_or(|own| *own == record.environment);
            let is_subscribed = self
                .subscriptions
                .get(key)
                .is_some_and(|kinds| kinds.contains(&kind));
            if !is_concerned || !is_subscribed {
                continue;
            }
            if let Err(error) = connection.notify::<AppEventNotification>(&params) {
                tracing::debug!(extension = %key.extension, %error, "app event not delivered");
            }
        }
    }
}
