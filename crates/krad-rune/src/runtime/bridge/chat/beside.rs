use super::super::Bridge;
use crate::{
    features::chat::{self as chat_view, Earlier, Messages, Meta, Model, ModelChoice},
    runtime::chat::feed::SharedChat,
};
use krad_domain::Effort;
use krad_protocol::{AgentRef, ChatAsk};
use rune::El;
use std::sync::Arc;

pub(crate) struct Shown<'a> {
    pub(crate) chat: &'a AgentRef,
    pub(crate) messages: Messages,
    pub(crate) status: Option<&'a str>,
    pub(crate) model_label: &'a str,
    pub(crate) effort: Option<Effort>,
    pub(crate) working: bool,
    pub(crate) width: f32,
    pub(crate) reduced: bool,
}

impl Bridge {
    pub(in crate::runtime::bridge) fn live_chat(&self, key: &AgentRef) -> Option<&Arc<SharedChat>> {
        self.summary
            .as_ref()
            .filter(|chat| chat.tail.chat == *key)
            .or_else(|| self.neighbors.get(key)?.live.as_ref())
    }

    pub(crate) fn live_beside(&self, key: &AgentRef) -> Option<&Arc<SharedChat>> {
        self.neighbors.get(key)?.live.as_ref()
    }

    pub(in crate::runtime::bridge) fn list_beside(&mut self) {
        let catalog = &self.composer.catalog;
        for (key, neighbor) in &mut self.neighbors {
            neighbor.models = neighbor
                .live
                .as_ref()
                .map_or_else(Vec::new, |chat| catalog.models(key, chat.state.harness));
        }
    }

    pub(crate) fn poll_beside(
        &mut self,
        model: &mut Model,
        key: &AgentRef,
        before: Option<&Arc<SharedChat>>,
    ) -> bool {
        let live = self.live_beside(key).cloned();
        let mut changed = false;
        if let Some(chat) = &live {
            self.request_models_of(chat);
            self.restore_reading(model, chat);
            if before.is_none_or(|before| !Arc::ptr_eq(before, chat)) {
                if let Some(before) = before {
                    model.preserve_page(before, chat);
                }
                model.receive_text(before.map(Arc::as_ref), chat);
                self.earlier_shown(chat);
                changed = true;
            }
        }
        let page = self
            .neighbors
            .get_mut(key)
            .and_then(|neighbor| neighbor.page.take());
        if let Some((end, result)) = page {
            if let Err(error) = model.receive_page(end, result) {
                self.errors.insert(key.clone(), error);
            }
            changed = true;
        }
        if let Some(action) = model.take_action() {
            if live.is_some() {
                self.configure(key.clone(), action);
            }
            changed = true;
        }
        let offers = model.take_offers();
        if !offers.is_empty() {
            if live.is_some() {
                self.offer_images(offers, model.pictures().len(), (key, model.seat));
            }
            changed = true;
        }
        if model.take_earlier() {
            self.request_earlier(key);
            changed = true;
        }
        for (id, name) in self.take_placed(key) {
            model.place_picture(None, &id, &name);
            changed = true;
        }
        changed
    }

    pub(crate) fn beside_view(&self, model: &Model, shown: &Shown<'_>, asks: &[ChatAsk]) -> El {
        let live = self.live_beside(shown.chat).map(Arc::as_ref);
        let state = live.map(|chat| &chat.state);
        let acp = state.and_then(|state| state.acp.as_ref());
        let (effort, efforts) = live.map_or_else(
            || (shown.effort, Vec::new()),
            |chat| self.composer.effort(chat),
        );
        let models: &[ModelChoice] = self
            .neighbors
            .get(shown.chat)
            .map_or(&[], |neighbor| &neighbor.models);
        let images = self.shown_images(shown.chat, &model.pictures());
        let problem = self
            .errors
            .get(shown.chat)
            .or(state.and_then(|state| state.problem.as_ref()))
            .map(String::as_str);
        chat_view::live_view(
            model,
            shown.messages.clone(),
            shown.working,
            problem,
            asks,
            &Meta {
                panel_width: Some(shown.width),
                reduced: shown.reduced,
                harness: state.map(|state| state.harness),
                agents: &[],
                model_id: state.and_then(|state| state.chosen_model.as_ref()),
                model_label: state
                    .and_then(|state| state.model.as_deref())
                    .unwrap_or(shown.model_label),
                effort,
                efforts: &efforts,
                permission_mode: state
                    .and_then(|state| state.permission_mode)
                    .filter(|_| acp.is_none_or(|acp| !acp.reported)),
                agent_modes: acp.and_then(|acp| acp.modes.as_ref()),
                models,
                listing_hint: self.chat_model_listing(shown.chat).hint(),
                workers: &[],
                queued: state.map_or(&[], |state| &state.queued),
                subagent_ask: None,
                earlier: live.map_or(Earlier::None, |chat| self.earlier(chat)),
                can_attach: self.images_supported && live.is_some(),
                images: &images,
                attaching: self.attaching(shown.chat),
                status: shown.status,
            },
        )
    }

    pub(in crate::runtime::bridge) fn beside_page(
        &mut self,
        key: &AgentRef,
        end: usize,
        result: Result<krad_protocol::ChatPage, String>,
    ) {
        if let Some(neighbor) = self.neighbors.get_mut(key) {
            neighbor.page = Some((end, result));
        }
    }
}
