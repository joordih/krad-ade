use super::draft::Returned;
use crate::{
    features::chat::{self, Seat},
    runtime::chat::feed::SharedChat,
};
use std::sync::Arc;

pub(super) struct Beside {
    pub(super) chat: chat::Model,
    pub(super) shown: Option<Arc<SharedChat>>,
    returned: Returned,
}

impl Default for Beside {
    fn default() -> Self {
        Self {
            chat: chat::Model::at(Seat::Subagent),
            shown: None,
            returned: Returned::default(),
        }
    }
}

impl Beside {
    pub(super) fn park(&mut self) {
        self.chat.close_popovers();
        self.chat.leave_live_page();
        self.chat.draft_mut().focused = false;
        self.shown = None;
    }

    pub(super) fn follow_edits(&mut self) {
        self.returned.follow_edits(self.chat.draft_text());
    }

    pub(super) fn give_back(&mut self, refused: &str, pictures: &[String]) {
        self.returned.give_back(self.chat.draft_mut(), refused);
        for (index, id) in pictures.iter().enumerate() {
            self.chat.restore_picture(index + 1, id);
        }
        self.follow_edits();
    }
}
