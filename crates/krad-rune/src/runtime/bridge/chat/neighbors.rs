use super::super::{Bridge, Request, Update};
use crate::{
    features::chat::{Messages, ModelChoice},
    runtime::chat::feed::{self, SharedChat},
    runtime::profile::{Transcript, TranscriptPage},
    ui::Load,
};
use krad_client::InProcess;
use krad_protocol::AgentRef;
use std::{collections::HashMap, sync::Arc};

#[derive(Default)]
pub(in crate::runtime::bridge) struct Observers(HashMap<AgentRef, feed::Watch>);

impl Observers {
    pub(in crate::runtime::bridge) fn observe(
        &mut self,
        client: &InProcess,
        key: AgentRef,
        visible: bool,
    ) {
        if visible {
            self.0
                .entry(key)
                .or_insert_with_key(|id| feed::watch(client, id.clone()));
        } else {
            self.0.remove(&key);
        }
    }

    pub(in crate::runtime::bridge) fn watch(&mut self, key: &AgentRef) -> Option<&mut feed::Watch> {
        self.0.get_mut(key)
    }

    pub(in crate::runtime::bridge) fn poll(&mut self, client: &InProcess, emit: &impl Fn(Update)) {
        self.0.retain(|key, watch| {
            if let Some((end, result)) = watch.sought() {
                emit(Update::Page(key.clone(), end, result));
            }
            match watch.poll(client) {
                Ok(Some(chat)) => {
                    emit(Update::Neighbor(Box::new(chat)));
                    true
                }
                Ok(None) => true,
                Err(_) => false,
            }
        });
    }
}

#[derive(Default)]
pub(in crate::runtime::bridge) struct Neighbor {
    observing: bool,
    pub(super) live: Option<Arc<SharedChat>>,
    pub(super) models: Vec<ModelChoice>,
    pub(super) page: Option<(usize, Result<krad_protocol::ChatPage, String>)>,
    saved: Load<TranscriptPage>,
}

impl Bridge {
    pub(crate) fn mount_neighbor(
        &mut self,
        key: AgentRef,
        source: Option<Transcript>,
        tx: &mut rune::Tx,
    ) {
        let neighbor = self.neighbors.entry(key).or_default();
        if let Some(source) = source {
            neighbor.saved.start(move || source.read());
        }
        tx.wake_after(std::time::Duration::ZERO);
    }

    pub(crate) fn keep_neighbor(&mut self, key: &AgentRef, tx: &mut rune::Tx) {
        if !self.neighbors.contains_key(key) {
            self.mount_neighbor(key.clone(), None, tx);
        }
    }

    pub(crate) fn unmount_neighbor(&mut self, key: &AgentRef) {
        if self.neighbors.remove(key).is_some_and(|n| n.observing) {
            if let Some(link) = &self.link {
                let _ = link.send.send(Request::Observe(key.clone(), false));
            }
        }
    }

    pub(in crate::runtime::bridge) fn disconnect_neighbors(&mut self) {
        for neighbor in self.neighbors.values_mut() {
            neighbor.observing = false;
            neighbor.live = None;
        }
    }

    pub(in crate::runtime::bridge) fn update_neighbor(&mut self, chat: SharedChat) {
        if let Some(neighbor) = self.neighbors.get_mut(&chat.tail.chat) {
            let harness = chat.state.harness;
            if neighbor
                .live
                .as_ref()
                .is_none_or(|live| live.state.harness != harness)
            {
                neighbor.models = self.composer.catalog.models(&chat.tail.chat, harness);
            }
            neighbor.live = Some(Arc::new(chat));
        }
    }

    pub(crate) fn poll_neighbors(&mut self, tx: &mut rune::Tx) -> bool {
        let mut changed = false;
        for (key, neighbor) in &mut self.neighbors {
            if self.connected && !neighbor.observing {
                if let Some(link) = &self.link {
                    neighbor.observing =
                        link.send.send(Request::Observe(key.clone(), true)).is_ok();
                }
            }
            changed |= neighbor.saved.poll(tx);
        }
        changed
    }

    pub(crate) fn neighbor(&self, key: &AgentRef) -> Result<Messages, &'static str> {
        let neighbor = self.neighbors.get(key).ok_or("Loading conversation…")?;
        if let Some(chat) = &neighbor.live {
            return Ok(Messages::Live(Arc::clone(chat)));
        }
        match &neighbor.saved {
            Load::Ready(page) => Ok(Messages::Saved(Arc::clone(&page.messages), 0)),
            Load::Pending(_) => Err("Loading conversation…"),
            Load::Failed(_) => Err("Could not read the saved conversation"),
            Load::Idle => Err("No messages yet"),
        }
    }
}
