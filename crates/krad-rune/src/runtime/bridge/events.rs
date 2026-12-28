use super::{composer, notices, Bridge, Phase, Request, Update};
use crate::features::chat as chat_view;
use krad_domain::{EffortSnap, ModelId};
use krad_protocol::{AgentRef, ChatCommand};
use rune::El;
use std::sync::mpsc::TryRecvError;

impl Bridge {
    pub(super) fn enter_read_only(&mut self, model: &mut chat_view::Model, reason: String) {
        self.prompts.clear();
        self.questions.clear();
        self.extensions.clear();
        self.offline = Some(reason);
        self.link = None;
        self.connected = false;
        self.disconnect_neighbors();
        self.inbox = notices::Inbox::default();
        self.answering.clear();
        self.reading.clear();
        self.summary = None;
        self.composer = composer::Shown::default();
        self.images_offline();
        self.tells.interrupted();
        model.submission_finished(false);
        for draft in self.drafts.values_mut() {
            draft.submission_finished(false);
        }
    }

    pub(super) fn apply(&mut self, model: &mut chat_view::Model, event: Update) {
        match event {
            Update::Neighbor(chat) => self.update_neighbor(*chat),
            Update::SignIn(change) => self.changed_prompt(change),
            Update::Question(change) => self.changed_question(change),
            Update::Extension(change) => self.extensions.push(change),
            Update::CommandFinished(key, result) => {
                if let Err(error) = result {
                    self.earlier_failed(&key);
                    self.errors.insert(key, error);
                } else {
                    self.errors.remove(&key);
                }
            }
            Update::Answered(key, id, result) => {
                if let Err(error) = result {
                    if self.answering.get(&key) == Some(&id) {
                        self.answering.remove(&key);
                    }
                    self.errors.insert(key, error);
                } else {
                    self.errors.remove(&key);
                }
            }
            Update::AppearanceResult(result) => self.appearance_error = result.err(),
            Update::Marks(update) => self.marks.push(update),
            Update::Sessions(changed) => self.sessions.push(changed),
            Update::Variant(update) => self.variants.updates.push(update),
            Update::Worktree(opened) => self.variants.opened = Some(*opened),
            Update::Kraddie(change) => self.companions.push(*change),
            Update::Artifact(news) => self.artifacts.push(news),
            Update::Settings(update) => self.settings.push(update),
            Update::Inbox(inbox) => self.replace_inbox(inbox),
            Update::ProfileDir(dir) => self.profile_dir = Some(dir),
            Update::Connected => {
                self.connected = true;
                self.images_supported = true;
            }
            Update::ReadOnly(reason) => self.enter_read_only(model, reason),
            Update::Delivered(key, result) => {
                let draft = if self.active.as_ref() == Some(&key) {
                    model
                } else {
                    self.drafts.entry(key.clone()).or_default()
                };
                draft.submission_finished(result.is_ok());
                self.images_delivered(&key, result.is_ok());
                if let Err(error) = result {
                    self.errors.insert(key, error);
                } else {
                    self.errors.remove(&key);
                }
            }
            Update::Told(key, result) => self.told(&key, result),
            Update::Failed(key, error) if self.active.as_ref() == Some(&key) => {
                self.earlier_failed(&key);
                self.problem = Some(error);
                self.summary = None;
                self.composer.show(None);
                model.close_popovers();
            }
            Update::Page(key, end, result) if self.active.as_ref() == Some(&key) => {
                if let Err(error) = model.receive_page(end, result) {
                    self.errors.insert(key, error);
                }
            }
            Update::Page(key, end, result) => self.beside_page(&key, end, result),
            Update::Chat(summary) if self.active.as_ref() == Some(&summary.tail.chat) => {
                if !summary
                    .asks
                    .iter()
                    .any(|ask| self.answering.get(&ask.chat) == Some(&ask.ask))
                {
                    self.answering.remove(&summary.tail.chat);
                }
                self.composer.show(Some(&summary));
                model.context.record(&summary.state.context);
                if let Some(previous) = &self.summary {
                    model.preserve_page(previous, &summary);
                }
                model.receive_text(self.summary.as_deref(), &summary);
                self.earlier_shown(&summary);
                self.summary = Some(summary.into());
                self.problem = None;
            }
            Update::Composer(catalog) => {
                self.composer.replace(*catalog, self.summary.as_deref());
                self.list_beside();
            }
            Update::ImageAttached(key, image) => {
                self.image_attached(model, &key, image);
                self.advance_first(model, &key);
            }
            Update::AttachFailed(key, ticket, error) => {
                self.cancel_first(model, &key);
                self.attach_failed(model, &key, ticket, error);
            }
            Update::ModelsRefused(key, error) => self.models_refused(key, error),
            _ => {}
        }
    }
    pub(crate) fn report(&mut self, problem: String) {
        if let Some(chat) = self.active.clone() {
            self.errors.insert(chat, problem);
        }
    }
    pub(crate) fn poll(
        &mut self,
        model: &mut chat_view::Model,
        key: Option<AgentRef>,
        ready: bool,
    ) -> bool {
        if ready && self.phase == Phase::Running && self.link.is_none() && self.offline.is_none() {
            if let Some(wake) = self.wake.clone() {
                self.start(wake);
            }
        }
        let mut changed = false;
        while let Some(link) = &self.link {
            let update = match link.receive.try_recv() {
                Ok(update) => update,
                Err(TryRecvError::Disconnected) => {
                    Update::ReadOnly("Runtime disconnected · Read only".into())
                }
                Err(TryRecvError::Empty) => break,
            };
            self.apply(model, update);
            changed = true;
        }
        let next = key.clone().filter(|_| self.connected);
        let shown = next
            .as_ref()
            .filter(|chat| {
                self.active.as_ref() == Some(*chat)
                    && self
                        .summary
                        .as_ref()
                        .is_some_and(|summary| summary.tail.chat == **chat)
            })
            .cloned();
        if shown.is_some() {
            model.leave_saved_page();
            if let Some(summary) = self.summary.clone() {
                self.request_models_of(&summary);
                self.restore_reading(model, &summary);
            }
        }
        if let Some(action) = model.take_action() {
            if let Some(chat) = &shown {
                self.configure(chat.clone(), action);
            }
            changed = true;
        }
        let offers = model.take_offers();
        if !offers.is_empty() {
            if let Some(chat) = shown.as_ref().filter(|_| !model.sending()) {
                self.offer_images(offers, model.pictures().len(), (chat, model.seat));
            }
            changed = true;
        }
        if model.take_earlier() {
            if let Some(chat) = next.as_ref() {
                self.request_earlier(chat);
            }
            changed = true;
        }
        let previous = self.active.as_ref().or(self.saved_chat.as_ref());
        if previous != key.as_ref() {
            model.close_popovers();
            if let Some(old) = previous {
                model.leave_saved_page();
                if self.active.is_some() {
                    model.leave_live_page();
                }
                self.drafts.insert(old.clone(), std::mem::take(model));
            }
            if let Some(new) = &key {
                *model = self.drafts.remove(new).unwrap_or_default();
            }
            model.reset_timeline();
            changed = true;
        }
        self.saved_chat = key.filter(|_| !self.connected);
        if next != self.active {
            self.composer.show(None);
            self.active = next;
            self.reading.clear();
            self.summary = None;
            self.problem = None;
            if let Some(link) = &self.link {
                let _ = link.send.send(Request::Select(self.active.clone()));
                if let Some(key) = self
                    .active
                    .as_ref()
                    .filter(|_| model.window() > chat_view::PAGE_SIZE)
                {
                    let _ = link.send.send(Request::Window(key.clone(), model.window()));
                }
            }
            changed = true;
        }
        changed
    }
    pub(super) fn configure(&mut self, key: AgentRef, action: chat_view::ComposerAction) {
        use chat_view::ComposerAction;
        let chat = key.clone();
        let command = match action {
            ComposerAction::SetModel(model) => {
                self.fit_effort(&key, &model);
                ChatCommand::SetModel { chat, model }
            }
            ComposerAction::SetEffort(effort) => ChatCommand::SetEffort {
                chat,
                effort: Some(effort),
            },
            ComposerAction::SetPermissionMode(mode) => {
                ChatCommand::SetPermissionMode { chat, mode }
            }
            ComposerAction::SetAgentMode(mode) => ChatCommand::SetAcpMode { chat, mode },
            ComposerAction::AttachmentError(reason) => {
                self.errors.insert(key, reason);
                return;
            }
        };
        self.send_choice(key, command);
    }

    fn fit_effort(&mut self, key: &AgentRef, model: &ModelId) {
        let Some(chat) = self.live_chat(key) else {
            return;
        };
        let effort = match self.composer.effort_for(chat, model) {
            EffortSnap::Kept => return,
            EffortSnap::Moved { to, .. } => Some(to),
            EffortSnap::Dropped(_) => None,
        };
        let chat = key.clone();
        self.send_choice(key.clone(), ChatCommand::SetEffort { chat, effort });
    }

    fn send_choice(&mut self, key: AgentRef, command: ChatCommand) {
        if !self.link.as_ref().is_some_and(|link| {
            link.send
                .send(Request::Configure(key.clone(), Box::new(command)))
                .is_ok()
        }) {
            self.errors.insert(key, "Runtime unavailable".into());
        }
    }
    pub(crate) fn chat_metrics(
        &self,
        key: Option<&AgentRef>,
    ) -> crate::features::session::header::Metrics {
        let Some(chat) = self
            .summary
            .as_ref()
            .filter(|chat| key == Some(&chat.tail.chat))
        else {
            return crate::features::session::header::Metrics::default();
        };
        crate::features::session::header::Metrics {
            working: chat.state.working,
            tokens: chat.state.context.tokens,
            window: chat.state.context.window,
            cost_cents: None,
        }
    }
    pub(crate) fn view(
        &self,
        model: &chat_view::Model,
        key: Option<&AgentRef>,
        panel_width: Option<f32>,
        reduced: bool,
    ) -> (&str, Option<El>) {
        let Some(key) = key else {
            return ("Read only", None);
        };
        if let Some(error) = self.offline.as_deref() {
            return (error, None);
        }
        if self.active.as_ref() != Some(key) {
            return ("Connecting…", None);
        }
        let Some(chat) = &self.summary else {
            return (self.problem.as_deref().unwrap_or("Opening chat…"), None);
        };
        let problem = self
            .errors
            .get(key)
            .or(chat.state.problem.as_ref())
            .map(String::as_str);
        let images = self.shown_images(key, &model.pictures());
        let acp = chat.state.acp.as_ref();
        let (effort, efforts) = self.composer.effort(chat);
        let agents = if model.is_picking_model() {
            self.offered_agents(key.environment.as_str(), chat.state.harness)
        } else {
            Vec::new()
        };
        (
            "Live",
            Some(chat_view::live_view(
                model,
                chat_view::Messages::Live(std::sync::Arc::clone(chat)),
                chat.state.working,
                problem,
                &chat.asks,
                &chat_view::Meta {
                    panel_width,
                    reduced,
                    harness: Some(chat.state.harness),
                    agents: &agents,
                    model_id: chat.state.chosen_model.as_ref(),
                    model_label: chat.state.model.as_deref().unwrap_or_default(),
                    effort,
                    efforts: &efforts,
                    permission_mode: chat
                        .state
                        .permission_mode
                        .filter(|_| acp.is_none_or(|acp| !acp.reported)),
                    agent_modes: acp.and_then(|acp| acp.modes.as_ref()),
                    models: &self.composer.models,
                    listing_hint: self.chat_model_listing(key).hint(),
                    workers: &self.composer.workers,
                    queued: &[],
                    status: None,
                    subagent_ask: self.subagent_ask(),
                    earlier: self.earlier(chat),
                    can_attach: self.images_supported,
                    images: &images,
                    attaching: self.attaching(key),
                },
            )),
        )
    }
}

#[cfg(debug_assertions)]
impl Bridge {
    pub(crate) fn snapshot_chat(
        &mut self,
        model: &mut chat_view::Model,
        chat: crate::runtime::chat::feed::SharedChat,
    ) {
        self.active = Some(chat.tail.chat.clone());
        self.apply(model, Update::Chat(Box::new(chat)));
    }
}
