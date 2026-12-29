use krad_domain::{ChatMessage, Effort, PermissionMode, Prompt, ResumeId, Speaker};
use krad_protocol::{AgentRef, ChatLaunch, EventKind, Reply};

use super::chat::TurnStop;
use super::summary::asks_of;
use super::{Chat, ChatWork, Chats};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Launch {
    Pending,
    Started,
    Failed(String),
}

fn launch_of(message: &ChatMessage) -> Launch {
    match (&message.speaker, &message.error) {
        (Speaker::Assistant, Some(error)) => Launch::Failed(error.clone()),
        (Speaker::Assistant, None) => Launch::Started,
        (Speaker::User, _) => Launch::Pending,
    }
}

impl Chat {
    fn launch(&self) -> Launch {
        if !self.asks.is_empty() {
            return Launch::Started;
        }
        self.messages
            .iter()
            .map(launch_of)
            .find(|launch| *launch != Launch::Pending)
            .unwrap_or(Launch::Pending)
    }

    fn start_failure(&self) -> Option<&str> {
        if self.generation != 0 || self.place.cloud.is_some() || !self.has_work() {
            return None;
        }
        self.problem.as_deref()
    }

    pub(super) fn shown_launch(&self) -> ChatLaunch {
        let asked = self.working || !self.outbox.is_empty();
        if asked && self.launch() == Launch::Pending {
            ChatLaunch::Starting
        } else {
            ChatLaunch::Answered
        }
    }
}

impl Chats {
    pub(crate) fn is_open(&self, id: &AgentRef) -> bool {
        self.open.contains_key(id)
    }

    pub(crate) fn rejoin(&self, id: &AgentRef, outbox: &mut Vec<EventKind>) -> bool {
        let Some(chat) = self.open.get(id) else {
            return false;
        };
        outbox.push(EventKind::ChatOpened {
            chat: id.clone(),
            state: Box::new(chat.state()),
        });
        outbox.extend(chat.messages.iter().enumerate().map(|(index, message)| {
            EventKind::ChatMessageAdded {
                chat: id.clone(),
                index,
                message: Box::new(message.clone()),
            }
        }));
        outbox.extend(asks_of(chat).into_iter().map(EventKind::ChatAsk));
        true
    }

    pub(crate) fn busy_in(&self, environment: &str) -> bool {
        self.open
            .keys()
            .any(|key| key.environment.as_str() == environment && self.is_busy(key))
    }

    pub(crate) fn was_stopped(&self, id: &AgentRef) -> bool {
        self.open
            .get(id)
            .is_some_and(|chat| chat.stop == TurnStop::Stopped)
    }

    pub(crate) fn is_busy(&self, id: &AgentRef) -> bool {
        self.open.get(id).is_some_and(|chat| {
            chat.working || chat.is_importing() || !chat.outbox.is_empty() || !chat.asks.is_empty()
        })
    }

    pub(crate) fn permission_mode(&self, id: &AgentRef) -> Option<PermissionMode> {
        self.open.get(id)?.choices.permission_mode
    }

    pub(crate) fn take_failed_check_in(
        &mut self,
        id: &AgentRef,
        outbox: &mut Vec<EventKind>,
    ) -> Option<String> {
        let chat = self.open.get_mut(id)?;
        if chat.generation != 0 || chat.cloud.is_some() || !chat.has_work() {
            return None;
        }
        let reason = chat.problem.clone()?;
        chat.outbox.pop_front()?;
        chat.tell_state(outbox);
        Some(reason)
    }

    pub(crate) fn start_failure(&self, id: &AgentRef) -> Option<&str> {
        self.open.get(id)?.start_failure()
    }

    pub(crate) fn launch(&self, id: &AgentRef) -> Launch {
        self.open
            .get(id)
            .map_or_else(|| Launch::Failed(String::new()), Chat::launch)
    }

    pub(crate) fn send_prompt(
        &mut self,
        id: &AgentRef,
        prompt: Prompt,
        work: &mut ChatWork<'_>,
    ) -> Reply {
        let reply = self.queue_prompt(id, prompt);
        self.flush(id, work);
        reply
    }

    pub(crate) fn stop_turn(&mut self, id: &AgentRef, outbox: &mut Vec<EventKind>) {
        let (reply, _) = self.interrupt(id, outbox);
        drop(reply);
    }

    pub(crate) fn resumes(&self) -> impl Iterator<Item = (&AgentRef, &ResumeId, bool)> {
        self.open
            .iter()
            .filter_map(|(id, chat)| Some((id, chat.resume.as_ref()?, chat.prompted())))
    }

    pub(crate) fn tail(&self, id: &AgentRef) -> Option<&[ChatMessage]> {
        self.open.get(id).map(|chat| chat.messages.as_slice())
    }
}

impl Chats {
    pub(crate) fn send_leader_prompt(
        &mut self,
        id: &AgentRef,
        effort: Option<Effort>,
        prompt: Prompt,
        work: &mut ChatWork<'_>,
    ) -> Reply {
        if effort.is_some()
            && self
                .open
                .get(id)
                .is_some_and(|chat| chat.choices.effort != effort)
        {
            self.set_effort(id, effort);
        }
        self.send_prompt(id, prompt, work)
    }

    pub(crate) fn matches_leader(&self, id: &AgentRef, role: &crate::TeamRole) -> bool {
        self.open
            .get(id)
            .is_some_and(|c| c.harness == role.agent && c.choices.model == role.model)
    }

    pub(crate) fn team_answer(&self, id: &AgentRef) -> Result<Option<&str>, &'static str> {
        let chat = self.open.get(id).ok_or("Chat closed")?;
        if chat.problem.is_some() {
            return Err("Agent unavailable");
        }
        if self.is_busy(id) || !chat.is_free() {
            return Ok(None);
        }
        let reply = chat
            .messages
            .last()
            .filter(|m| {
                m.speaker == Speaker::Assistant
                    && m.error.is_none()
                    && !m.running
                    && !m.text.trim().is_empty()
            })
            .ok_or("Agent stopped without a report")?;
        Ok(Some(reply.text.as_str()))
    }
}
