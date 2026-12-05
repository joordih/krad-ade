use gpui_kit::Context;
use krad_domain::{Mention, RuntimeId, TerminalId};
use krad_protocol::{AgentRef, ChatAsk, ChatState, ChatSummary, EventKind, MirrorChange};
use std::time::Instant;

use super::super::super::super::ask::Waiting;
use super::super::super::super::EnvironmentShell;
use super::super::super::{anchor, Backend, ChatPlace, ChatView};
use super::super::structured_chat;
use super::shown::shown_problem;

fn runtime_chat<'a>(
    shell: &'a mut EnvironmentShell,
    place: &ChatPlace,
    id: TerminalId,
) -> Option<&'a mut ChatView> {
    structured_chat(shell, place, id)
}

fn place_of(runtime: RuntimeId, chat: &AgentRef) -> ChatPlace {
    ChatPlace {
        runtime,
        environment: chat.environment.clone(),
    }
}

impl EnvironmentShell {
    pub(in crate::environment_shell) fn chat_event_heard(
        &mut self,
        runtime: RuntimeId,
        kind: EventKind,
        cx: &mut Context<Self>,
    ) {
        if let EventKind::ChatImageAttached { chat, image } = kind {
            let place = place_of(runtime, &chat);
            self.attach(&place, chat.terminal, vec![Mention::Image(image)], cx);
            return self.fetch_shown_images(&place, chat.terminal, cx);
        }
        let Some(place) = kind.chat().map(|chat| place_of(runtime, chat)) else {
            return;
        };
        let place = &place;
        match kind {
            EventKind::ChatOpened { chat, state } | EventKind::ChatState { chat, state } => {
                self.runtime_chat_state(place, chat.terminal, *state);
            }
            EventKind::ChatAsk(ask) => self.runtime_chat_ask(place, ask),
            EventKind::ChatAskSettled { chat, ask } => {
                if let Some(chat) = runtime_chat(self, place, chat.terminal) {
                    chat.chat.asks_mut().forget_chat_ask(ask);
                }
            }
            log => self.runtime_chat_log(place, &log, cx),
        }
    }

    pub(in crate::environment_shell) fn runtime_chats_replaced(
        &mut self,
        runtime: RuntimeId,
        summaries: Vec<ChatSummary>,
    ) {
        for summary in summaries {
            let ChatSummary { state, tail, asks } = summary;
            let place = place_of(runtime, &tail.chat);
            let id = tail.chat.terminal;
            if let Some(shown) = runtime_chat(self, &place, id) {
                shown.chat.messages = tail.messages;
                shown.opened_thoughts.clear();
                shown.tool_groups.clear();
                shown.thread.remeasure();
                if let Some(structured) = shown.chat.structured_mut() {
                    structured.shown.starts_at(tail.from);
                }
            }
            for ask in asks {
                self.runtime_chat_ask(&place, ask);
            }
            self.runtime_chat_state(&place, id, state);
        }
    }

    fn runtime_chat_log(&mut self, place: &ChatPlace, kind: &EventKind, cx: &mut Context<Self>) {
        let Some(id) = kind.chat().map(|chat| chat.terminal) else {
            return;
        };
        let Some(shown) = runtime_chat(self, place, id) else {
            return;
        };
        let followed = anchor::follows_tail(shown.anchor, &shown.thread);
        let Backend::Structured(structured) = &mut shown.chat.backend else {
            return;
        };
        let change = structured
            .shown
            .window(&mut shown.chat.messages)
            .apply(kind);
        match change {
            Some(MirrorChange::Message(_)) => {
                if followed {
                    shown.thread.scroll_to_end();
                }
                if !matches!(kind, EventKind::ChatMessageAppended { .. }) {
                    self.fetch_shown_images(place, id, cx);
                }
            }
            Some(MirrorChange::Prepended(_)) => self.page_in_earlier(place, id, cx),
            Some(MirrorChange::Cut(_)) => self.runtime_chat_cut(place, id, cx),
            Some(MirrorChange::State | MirrorChange::Asks) | None => {}
        }
    }

    fn runtime_chat_cut(&mut self, place: &ChatPlace, id: TerminalId, cx: &mut Context<Self>) {
        let Some(shown) = runtime_chat(self, place, id) else {
            return;
        };
        let len = shown.chat.messages.len();
        shown.opened_thoughts.retain(|(message, _)| *message < len);
        shown.tool_groups.retain(|(message, _), _| *message < len);
        shown.thread.remeasure();
        let rewound = shown
            .chat
            .structured_mut()
            .is_some_and(|structured| std::mem::take(&mut structured.rewinding));
        if rewound {
            shown.editing = None;
            shown.pins_latest = true;
            shown.start_glide(Instant::now());
            if let Some(env) = place.local() {
                let env = env.clone();
                self.files_rewind_settled(&env, id, true, cx);
            }
        }
    }

    fn runtime_chat_ask(&mut self, place: &ChatPlace, ask: ChatAsk) {
        let id = ask.chat.terminal;
        let Some(shown) = runtime_chat(self, place, id) else {
            return;
        };
        if shown.chat.asks().holds_chat_ask(ask.ask) {
            return;
        }
        shown.chat.asks_mut().push(Waiting::of_runtime(ask));
    }

    fn runtime_chat_state(&mut self, place: &ChatPlace, id: TerminalId, state: ChatState) {
        let Some(shown) = runtime_chat(self, place, id) else {
            return;
        };
        shown.chat.problem = shown_problem(&state);
        shown.chat.resume_at = state.resume_at;
        if state.origin.is_some() {
            shown.chat.origin = state.origin;
        }
        let Backend::Structured(structured) = &mut shown.chat.backend else {
            return;
        };
        structured.shown.take_state(&state);
        if let Some(acp) = state.acp.as_ref() {
            structured.acp.adopt(acp);
        }
        structured.adopt_catalog(state.commands.clone(), state.account.clone());
        structured.launch = state.launch;
        if state.working {
            structured.working = true;
        } else {
            structured.ends_turn();
        }
        structured.model.clone_from(&state.model);
        structured.permission_mode = state.permission_mode;
        structured.context_tokens = state.context.tokens;
        structured.context_window = state.context.window;
        let resumed = state
            .resume
            .filter(|resume| structured.session.history() != Some(resume));
        if let Some(resume) = resumed {
            structured.session_reported(resume);
        }
    }
}
