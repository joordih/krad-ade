use krad_chat::{new_session_id, LiveSession, ResumeRefused, SlashCommand};
use krad_domain::{Prompt, ResumeId};
use krad_protocol::EventKind;
use std::time::SystemTime;

use super::{Chat, Participation};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Batch {
    pub(in crate::chats) commands: Vec<SlashCommand>,
    pub(in crate::chats) message: Option<Prompt>,
}

impl Batch {
    fn results(&self) -> usize {
        self.commands.len() + usize::from(self.message.is_some())
    }
}

impl Chat {
    pub(in crate::chats) fn begin_work(&mut self) {
        if !self.working {
            self.working_since = Some(SystemTime::now());
        }
        self.working = true;
    }

    pub(in crate::chats) fn end_work(&mut self) {
        self.working = false;
        self.working_since = None;
    }

    pub(in crate::chats) fn is_free(&self) -> bool {
        !self.working
            && self.asks.is_empty()
            && self.rewinding.is_none()
            && self.checkpointing.is_none()
    }

    pub(in crate::chats) fn sends_now(&self) -> bool {
        self.harness.hears_mid_turn()
            && self.working
            && self.live().is_some()
            && self.asks.is_empty()
            && self.rewinding.is_none()
            && self.checkpointing.is_none()
    }

    pub(in crate::chats) fn waits_to_rewind(&self) -> bool {
        self.rewinding
            .as_ref()
            .is_some_and(|rewinding| rewinding.order.is_some())
    }

    pub(in crate::chats) fn start_rewind(&mut self) {
        let order = self
            .rewinding
            .as_mut()
            .and_then(|rewinding| rewinding.order.take());
        if let (Some(order), Some(live)) = (order, self.live()) {
            live.rewind(order);
        }
    }

    pub(in crate::chats) fn drop_waiting_rewind(&mut self) -> bool {
        let waiting = self
            .rewinding
            .take_if(|rewinding| rewinding.order.is_some())
            .is_some();
        if waiting {
            self.end_work();
        }
        waiting
    }

    pub(in crate::chats) fn has_work(&self) -> bool {
        self.is_free() && (!self.commands.is_empty() || !self.outbox.is_empty())
    }

    pub(in crate::chats) fn take_batch(&mut self) -> Batch {
        Batch {
            commands: std::mem::take(&mut self.commands),
            message: self.outbox.pop_front(),
        }
    }

    pub(in crate::chats) fn handed_over(&mut self, batch: Batch) {
        self.outstanding += batch.results();
        if batch.message.is_some() {
            self.participation = Participation::Prompted;
            self.begin_work();
        }
        self.last_batch = Some(batch);
    }

    pub(in crate::chats) fn prompted(&self) -> bool {
        self.participation == Participation::Prompted
    }

    pub(in crate::chats) fn session_reported(&mut self, resume: ResumeId) {
        self.confirmed = true;
        self.resume = Some(resume.clone());
        self.session = LiveSession::Resume(resume);
    }

    pub(in crate::chats) fn opens_turn(&mut self) -> bool {
        if self.working || self.outstanding > 0 {
            return false;
        }
        self.outstanding = 1;
        self.begin_work();
        true
    }

    pub(in crate::chats) fn closes_turn(&mut self, ended: bool) -> bool {
        self.outstanding = self.outstanding.saturating_sub(1);
        if ended {
            self.outstanding = 0;
        }
        if self.outstanding > 0 {
            return false;
        }
        self.end_work();
        true
    }

    pub(in crate::chats) fn retries(
        &mut self,
        refused: &ResumeRefused,
        outbox: &mut Vec<EventKind>,
    ) -> Option<Batch> {
        match refused {
            ResumeRefused::MissingConversation(_) => {
                let batch = self.falls_back(outbox)?;
                if self.acp.is_some() {
                    self.notices.push(refused.to_string());
                }
                Some(batch)
            }
            ResumeRefused::TurnNotDropped(_) => self.drops_turn_again(outbox),
        }
    }

    fn falls_back(&mut self, outbox: &mut Vec<EventKind>) -> Option<Batch> {
        let reported = self.confirmed || self.live().is_some();
        if self.fell_back || reported || self.session.history().is_none() {
            return None;
        }
        self.fell_back = true;
        self.session = LiveSession::Start(new_session_id());
        self.retire_live(outbox);
        self.outstanding = 0;
        Some(self.last_batch.take().unwrap_or_default())
    }

    fn drops_turn_again(&mut self, outbox: &mut Vec<EventKind>) -> Option<Batch> {
        let LiveSession::Cut(cut) = &mut self.session else {
            return None;
        };
        if self.confirmed {
            return None;
        }
        cut.drops.take()?;
        self.retire_live(outbox);
        self.outstanding = 0;
        Some(self.last_batch.take().unwrap_or_default())
    }
}
