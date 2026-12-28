use super::{start_chat, Model, Page};
use crate::features::chat as chat_view;
use krad_domain::AgentPreset;
use krad_protocol::AgentRef;
use rune::{col, El, Key, KeyEvent, Tx};

pub(super) struct Switch {
    chat: AgentRef,
    home: start_chat::Model,
}

impl Model {
    fn can_switch_agent(&self) -> bool {
        match self.page {
            Page::Session => {
                self.tab_session().is_some_and(|s| s.placement.is_none())
                    && !self.bridge.read_only()
            }
            Page::Editor => self.editor_chat_target().is_some(),
            _ => false,
        }
    }

    pub(crate) fn switch_agent(&mut self, target: AgentPreset, tx: &mut Tx) {
        if !self.can_switch_agent()
            || self.chat.sending()
            || self.creation.pending()
            || !self.can_create_chat()
            || self.creation.switch.is_some()
        {
            return;
        }
        let Some(key) = self.chat_key() else { return };
        let Some(chat) = self
            .bridge
            .context_chat()
            .filter(|chat| chat.tail.chat == key && chat.asks.is_empty())
            .cloned()
        else {
            return;
        };
        self.creation.switch = Some(Box::new(Switch {
            chat: key,
            home: std::mem::take(&mut self.start_chat),
        }));
        self.start_chat.voice = std::mem::take(&mut self.chat.voice);
        self.start_chat.follow_chat(chat.state.harness, None);
        self.sync_new_chat();
        self.start_chat
            .prepare_switch(&chat, target, self.chat.draft_text());
        self.sync_new_chat();
        self.start_chat.open_models(tx);
    }

    pub(crate) fn close_start_picker(&mut self, tx: &mut Tx) -> bool {
        let was_open = self.start_chat.close_picker(tx);
        if was_open && self.start_chat.is_undecided() {
            self.cancel_switch();
            tx.focus("chat-draft", false);
        }
        was_open
    }

    pub(crate) fn return_to_agent(&mut self) {
        self.cancel_switch();
        self.chat.close_popovers();
        self.chat.toggle_agents();
    }

    pub(crate) fn cancel_switch(&mut self) {
        if let Some(switch) = self.creation.switch.take() {
            self.bridge
                .keep_switch_draft(&mut self.chat, &switch.chat, &mut self.start_chat);
            self.start_chat = switch.home;
        }
    }

    pub(in crate::shell) fn switch_escape(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if self.creation.switch.is_none() || event.key != Key::Escape {
            return false;
        }
        if !self.close_start_picker(tx) && !self.start_chat.close_preview() {
            self.cancel_switch();
            tx.focus("chat-draft", false);
        }
        true
    }

    pub(in crate::shell) fn poll_switch(&mut self) -> bool {
        let Some(switch) = &self.creation.switch else {
            return false;
        };
        let source = self
            .bridge
            .context_chat()
            .filter(|chat| {
                self.can_switch_agent()
                    && self.chat_key().as_ref() == Some(&switch.chat)
                    && self.start_chat.same_source(chat)
            })
            .cloned();
        if let Some(chat) = source {
            return self.start_chat.follow_source(&chat);
        }
        self.cancel_switch();
        true
    }

    pub(super) fn submit_switch(&mut self) {
        self.poll_switch();
        if !self.start_chat.can_start(false) || self.chat.sending() {
            return;
        }
        let Some(switch) = &self.creation.switch else {
            return;
        };
        let Some(chat) = self.bridge.context_chat() else {
            return;
        };
        let (offers, _) = self
            .bridge
            .workspace_models(switch.chat.environment.as_str(), self.start_chat.harness);
        let change = krad_runtime::ChatHandoff {
            chat: switch.chat.clone(),
            source: chat.state.harness,
            expected_len: chat.tail.len,
            target: self.start_chat.harness,
            choice: self.start_chat.chat_choice(offers),
            prompt: krad_domain::Prompt::new(&self.start_chat.transfer_message(offers), Vec::new()),
        };
        if self.bridge.handoff(change) {
            self.chat
                .start_submission(self.start_chat.draft.text.clone());
            self.cancel_switch();
        }
    }

    pub(in crate::shell) fn session_conversation(
        &self,
        key: Option<&AgentRef>,
        width: f32,
        reduced: bool,
    ) -> (&str, Option<El>) {
        if let Some(switch) = &self.creation.switch {
            if let Some(chat) = self
                .bridge
                .context_chat()
                .filter(|chat| key == Some(&switch.chat) && self.start_chat.same_source(chat))
            {
                let (offers, hint) = self
                    .bridge
                    .workspace_models(switch.chat.environment.as_str(), self.start_chat.harness);
                let history = chat_view::timeline(
                    &self.chat,
                    chat_view::Messages::Live(chat.clone()),
                    chat.state.working,
                    self.bridge.context_history(chat),
                    reduced,
                );
                return (
                    "Live",
                    Some(
                        col()
                            .grow(1.)
                            .min_w(0.)
                            .min_h(0.)
                            .items_center()
                            .px(12.)
                            .pb(12.)
                            .gap(8.)
                            .child(history)
                            .child(self.start_chat.switch_dock(
                                offers,
                                hint,
                                self.display.beta().model_picker,
                                width,
                            )),
                    ),
                );
            }
        }
        self.bridge.view(
            &self.chat,
            key,
            (self.page == Page::Editor).then_some(width),
            reduced,
        )
    }
}
