use super::{AgentRef, Bridge, Job, Offer, Request, UNAVAILABLE};
use crate::features::chat::{Model, Seat};

#[derive(Debug)]
pub(super) struct Submission {
    text: String,
    offers: std::iter::Enumerate<std::vec::IntoIter<Offer>>,
}

impl Bridge {
    pub(super) fn draft_of<'a>(
        &'a mut self,
        current: &'a mut Model,
        chat: &AgentRef,
    ) -> &'a mut Model {
        if self.active.as_ref() == Some(chat) {
            current
        } else {
            self.drafts.entry(chat.clone()).or_default()
        }
    }

    pub(crate) fn send_first(
        &mut self,
        current: &mut Model,
        chat: &AgentRef,
        text: String,
        offers: Vec<Offer>,
    ) {
        self.draft_of(current, chat).start_submission(text.clone());
        self.attached.entry(chat.clone()).or_default().first = Some(Submission {
            text,
            offers: offers.into_iter().enumerate(),
        });
        self.advance_first(current, chat);
    }

    pub(in crate::runtime::bridge) fn cancel_first(
        &mut self,
        current: &mut Model,
        chat: &AgentRef,
    ) {
        if let Some(remaining) = self
            .attached
            .get_mut(chat)
            .and_then(|state| state.first.take())
        {
            self.draft_of(current, chat).submission_finished(false);
            for (index, offer) in remaining.offers {
                if !self.offer_image(offer, Some(index + 1), (chat, Seat::Main)) {
                    self.draft_of(current, chat).drop_picture(index + 1);
                }
            }
        }
    }

    pub(in crate::runtime::bridge) fn advance_first(
        &mut self,
        current: &mut Model,
        chat: &AgentRef,
    ) {
        let Some(state) = self
            .attached
            .get_mut(chat)
            .filter(|state| state.waiting.is_empty())
        else {
            return;
        };
        let Some(submission) = &mut state.first else {
            return;
        };
        if let Some((index, offer)) = submission.offers.next() {
            if self.offer_image(offer, Some(index + 1), (chat, Seat::Main)) {
                return;
            }
            self.draft_of(current, chat).drop_picture(index + 1);
        } else if !state.images.is_empty() {
            let images = state.images.clone();
            let text = std::mem::take(&mut submission.text);
            let request = Request::Images(Job::Send(chat.clone(), text, images));
            if self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(request).is_ok())
            {
                if let Some(state) = self.attached.get_mut(chat) {
                    state.first = None;
                }
                return;
            }
        }
        self.cancel_first(current, chat);
        self.errors.insert(chat.clone(), UNAVAILABLE.into());
    }
}
