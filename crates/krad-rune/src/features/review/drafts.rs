use super::Model;
use krad_domain::review::{DiscussionId, MergeRequestIid};
use krad_protocol::{RequestRef, ReviewWrite};
use rune::TextEdit;
use std::{collections::HashMap, mem};

#[derive(Default)]
pub(super) struct Draft {
    pub(super) comment: TextEdit,
    pub(super) reply_to: Option<DiscussionId>,
    pub(super) reply: TextEdit,
    threads: HashMap<DiscussionId, TextEdit>,
}

impl Draft {
    fn has_text(&self) -> bool {
        !self.comment.text.is_empty() || !self.reply.text.is_empty() || !self.threads.is_empty()
    }

    fn acknowledge(&mut self, write: &ReviewWrite) {
        match write {
            ReviewWrite::Comment { body } if self.comment.text.trim() == body => {
                self.comment = TextEdit::default();
            }
            ReviewWrite::Reply { discussion, body } => {
                if self.reply_to.as_ref() == Some(discussion) {
                    if self.reply.text.trim() == body {
                        self.reply_to = None;
                        self.reply = TextEdit::default();
                    }
                } else if self
                    .threads
                    .get(discussion)
                    .is_some_and(|draft| draft.text.trim() == body)
                {
                    self.threads.remove(discussion);
                }
            }
            _ => {}
        }
    }
}

impl Model {
    pub(super) fn is_current(&self, request: &RequestRef) -> bool {
        self.project.as_ref() == Some(&request.project) && self.selected_iid == Some(request.iid)
    }

    pub(super) fn switch_request(&mut self, next: Option<MergeRequestIid>) {
        if self.selected_iid == next {
            return;
        }
        self.expanded_threads.clear();
        let draft = mem::take(&mut self.draft);
        if let Some(old) = self.selected_iid.filter(|_| draft.has_text()) {
            self.drafts.insert(old, draft);
        }
        self.selected_iid = next;
        self.draft = next
            .and_then(|iid| self.drafts.remove(&iid))
            .unwrap_or_default();
    }

    pub(super) fn confirm_draft(&mut self, request: &RequestRef, write: &ReviewWrite) {
        if self.is_current(request) {
            self.draft.acknowledge(write);
        } else if self.project.as_ref() == Some(&request.project) {
            if let Some(draft) = self.drafts.get_mut(&request.iid) {
                draft.acknowledge(write);
                if !draft.has_text() {
                    self.drafts.remove(&request.iid);
                }
            }
        }
    }

    pub(super) fn start_reply(&mut self, discussion: DiscussionId) {
        if self.reply_open(&discussion) {
            return;
        }
        let draft = &mut self.draft;
        if let Some(previous) = draft
            .reply_to
            .take()
            .filter(|_| !draft.reply.text.is_empty())
        {
            draft.threads.insert(previous, mem::take(&mut draft.reply));
        }
        draft.reply = draft.threads.remove(&discussion).unwrap_or_default();
        draft.reply_to = Some(discussion);
    }

    pub(super) fn cancel_reply(&mut self) {
        self.draft.reply_to = None;
        self.draft.reply = TextEdit::default();
    }
}
