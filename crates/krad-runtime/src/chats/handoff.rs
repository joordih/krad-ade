use super::{runs_in_runtime, ChatBrief, ChatStart, ChatWork, Chats, UNKNOWN_CHAT};
use crate::runtime::refused;
use krad_domain::{
    new_session_id, AcpWanted, AgentPreset, ChatChoice, LiveSession, NodeKind, Prompt,
};
use krad_protocol::{AgentRef, ErrorCode, Reply};

/// Replace an idle provider while retaining its conversation and terminal identity.
pub struct ChatHandoff {
    pub chat: AgentRef,
    pub source: AgentPreset,
    pub expected_len: usize,
    pub target: AgentPreset,
    pub choice: ChatChoice,
    pub prompt: Prompt,
}

impl std::fmt::Debug for ChatHandoff {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChatHandoff")
            .field("chat", &self.chat)
            .field("target", &self.target)
            .finish_non_exhaustive()
    }
}

impl Chats {
    pub(crate) fn handoff(&mut self, change: ChatHandoff, work: &mut ChatWork<'_>) -> Reply {
        let ChatHandoff {
            chat: id,
            source,
            expected_len,
            target,
            choice,
            prompt,
        } = change;
        let Some(current) = self.open.get(&id) else {
            return refused(ErrorCode::NotFound, UNKNOWN_CHAT);
        };
        if current.harness != source
            || current.messages.len() != expected_len
            || !current.is_free()
            || matches!(current.shown, super::chat::Shown::ReadingEarlier(_))
            || !current.commands.is_empty()
            || !current.outbox.is_empty()
            || current.outstanding != 0
        {
            return refused(
                ErrorCode::Busy,
                "Conversation changed. Review the latest messages before switching.",
            );
        }
        let Some(env) = work.facts.environments.data(&id.environment) else {
            return refused(ErrorCode::NotFound, UNKNOWN_CHAT);
        };
        let supported = env.nodes.iter().any(|node| {
            node.id == id.terminal && node.kind == NodeKind::Chat && node.cloud.is_none()
        }) && env
            .session_of(id.terminal)
            .and_then(|key| env.session(key))
            .is_some_and(|s| s.cloud.is_none());
        if !supported
            || current.cloud.is_some()
            || !runs_in_runtime(target)
            || source == target
            || prompt.is_empty()
            || work.facts.place(&id).is_none()
        {
            return refused(
                ErrorCode::Unsupported,
                "This chat cannot switch to that agent.",
            );
        }
        let Some(mut old) = self.open.remove(&id) else {
            return refused(ErrorCode::NotFound, UNKNOWN_CHAT);
        };
        let start = ChatStart {
            harness: target,
            brief: ChatBrief {
                model: choice.model,
                effort: choice.effort,
                permission_mode: choice.mode,
                acp: AcpWanted {
                    mode: choice.agent_mode,
                    effort: choice.effort,
                    ..AcpWanted::default()
                },
                ..ChatBrief::default()
            },
            prepared: None,
            session: LiveSession::Start(new_session_id()),
            messages: std::mem::take(&mut old.messages),
            queued: vec![prompt],
            notices: Vec::new(),
        };
        let before = work.outbox.len();
        self.launch_chat(&id, start, Some(&old), work);
        if let Some(reason) = self
            .open
            .get(&id)
            .filter(|c| c.live.is_none())
            .and_then(|c| c.problem.clone())
        {
            if let Some(mut failed) = self.open.remove(&id) {
                old.messages = std::mem::take(&mut failed.messages);
            }
            self.open.insert(id, old);
            work.outbox.truncate(before);
            return refused(ErrorCode::Unavailable, &reason);
        }
        if let Some(live) = old.live {
            live.stop();
        }
        Reply::Accepted
    }
}
