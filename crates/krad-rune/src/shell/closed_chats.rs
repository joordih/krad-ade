use super::{archive, navigation::Place, Load, Menu, Model, OpenTab};
use crate::runtime::mutations::archive::Target;
use krad_domain::{EnvironmentData, EnvironmentName, NodeKind, TerminalId};
use krad_protocol::AgentRef;
use krad_runtime::{ArchiveAction, ArchiveChange};
use rune::Tx;
use std::sync::Arc;

const SENDING: &str = "Wait for the message to be sent before closing this chat.";
const DRAFTING: &str = "Send or clear the new chat draft first.";

#[derive(Default)]
pub(super) struct Closings {
    pending: Vec<Closing>,
    error: Option<String>,
}

impl Closings {
    pub(super) fn problem(&self) -> Option<&str> {
        self.error.as_deref()
    }
}

struct Closing {
    place: Place,
    chats: Vec<TerminalId>,
    request: Load<Box<EnvironmentData>>,
}

pub(super) struct Planned {
    place: Place,
    change: ArchiveChange,
}

impl Model {
    fn closes_for_good(&self, tab: &OpenTab) -> Option<(Place, TerminalId)> {
        let env = self.environment().filter(|env| env.local)?;
        let session = self.tab_owner(tab)?;
        let id = session.id?;
        let pane = session
            .panes
            .iter()
            .find(|pane| Some(pane.id) == tab.id())?;
        let is_kept = pane.kind == NodeKind::Chat
            && session.placement.is_none()
            && !session.panes.iter().any(|pane| pane.cloud)
            && !self.bridge.worker_session(&env.id, id)
            && self.bridge.connected()
            && !self.bridge.read_only();
        is_kept.then(|| ((env.id.clone(), id), pane.id))
    }

    pub(super) fn plan_closing(&self, tabs: &[OpenTab]) -> Result<Vec<Planned>, &'static str> {
        let mut planned: Vec<Planned> = Vec::new();
        for tab in tabs {
            let Some((place, chat)) = self.closes_for_good(tab) else {
                continue;
            };
            let environment = EnvironmentName::new(place.0.clone());
            let key = AgentRef {
                environment: environment.clone(),
                terminal: chat,
            };
            if self.bridge.is_sending(&key, &self.chat) {
                return Err(SENDING);
            }
            if let Some(plan) = planned.iter_mut().find(|plan| plan.place == place) {
                if let ArchiveAction::CloseChats(chats) = &mut plan.change.action {
                    chats.push(chat);
                }
                continue;
            }
            if self
                .creation
                .has_session_draft(&place.0, place.1, &self.start_chat)
            {
                return Err(DRAFTING);
            }
            let Some((env, group)) = self
                .environment()
                .and_then(|env| Some((env, env.groups.get(tab.group)?)))
            else {
                continue;
            };
            let Some(id) = group.id.filter(|_| group.root.is_absolute()) else {
                continue;
            };
            planned.push(Planned {
                place,
                change: ArchiveChange {
                    environment,
                    group: id,
                    root: group.root.clone(),
                    archive: Arc::clone(&env.archive),
                    action: ArchiveAction::CloseChats(vec![chat]),
                },
            });
        }
        Ok(planned)
    }

    pub(super) fn refuse_closing(&mut self, reason: &str) {
        self.closings.error = Some(reason.to_owned());
    }

    pub(super) fn close_for_good(&mut self, planned: Vec<Planned>) {
        self.closings.error = None;
        for Planned { place, change } in planned {
            let request = self.bridge.change_archive(&change, &self.chat);
            let ArchiveAction::CloseChats(chats) = change.action else {
                continue;
            };
            self.closings.pending.push(Closing {
                place,
                chats,
                request,
            });
        }
    }

    pub(super) fn poll_closings(&mut self, tx: &mut Tx) -> bool {
        let mut is_changed = false;
        for mut closing in std::mem::take(&mut self.closings.pending) {
            closing.request.poll(tx);
            match closing.request {
                Load::Pending(_) => self.closings.pending.push(closing),
                Load::Failed(reason) => {
                    self.show_tabs_again(&closing.place, &closing.chats);
                    self.closings.error = Some(reason);
                    is_changed = true;
                }
                Load::Idle | Load::Ready(_) => is_changed = true,
            }
        }
        is_changed
    }

    fn show_tabs_again(&mut self, place: &Place, chats: &[TerminalId]) {
        self.show_saved_tabs(place, chats);
        let is_shown = self.environment().is_some_and(|env| env.id == place.0)
            && self
                .selected()
                .and_then(|index| self.group()?.sessions.get(index)?.id)
                == Some(place.1);
        if is_shown {
            self.detail.hidden.retain(|id| !chats.contains(id));
        }
    }

    pub(super) fn closed_items(&self) -> Vec<archive::Row> {
        self.environment()
            .zip(self.group().and_then(|group| group.id))
            .map_or_else(Vec::new, |(env, group)| {
                archive::closed(&env.archive, group, "")
            })
    }

    pub(super) fn has_closed_items(&self) -> bool {
        self.environment()
            .zip(self.group().and_then(|group| group.id))
            .is_some_and(|(env, group)| {
                env.archive.chats.iter().any(|chat| chat.group == group)
                    || env.archive.sessions.iter().any(|kept| kept.group == group)
            })
    }

    pub(super) fn reopen_closed(&mut self, target: Target) {
        if self.menu != Menu::Chats || self.archive.pending() {
            return;
        }
        self.choose_archive(None);
        self.reopen(target);
    }
}
