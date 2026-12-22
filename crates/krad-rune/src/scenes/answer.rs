use super::snapshots::subagents;
use crate::{
    runtime::chat::feed::{SharedChat, SharedPage},
    State,
};
use krad_domain::{AgentPreset, ChatMessage, EnvironmentName, Speaker, TerminalId};
use krad_protocol::{AgentRef, ChatState};

const ANSWER: &str = include_str!("answer.md");
const WORKER: TerminalId = TerminalId(8);

fn chat(chat: AgentRef) -> SharedChat {
    let talk = [
        ChatMessage::new(Speaker::User, "How is the workspace split?".into()),
        ChatMessage::new(Speaker::Assistant, ANSWER.into()),
    ];
    let mut state = ChatState::new(AgentPreset::ClaudeCode);
    state.alive = true;
    SharedChat {
        state,
        asks: Vec::new(),
        tail: SharedPage {
            chat,
            from: 0,
            len: talk.len(),
            messages: talk.into_iter().collect(),
        },
    }
}

pub(super) fn show(s: &mut State) {
    subagents(s, false);
    let worker = AgentRef {
        environment: EnvironmentName::new("main".into()),
        terminal: WORKER,
    };
    if let Some(lead) = s.home.selected_chat_key() {
        s.home.bridge.snapshot_chat(&mut s.home.chat, chat(lead));
    }
    s.home.bridge.snapshot_neighbor(chat(worker.clone()));
    s.home.open_subagent(&worker);
}
