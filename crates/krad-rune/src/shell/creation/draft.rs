use super::{Load, Model, Page, Place, SavedDraft};

impl Model {
    pub(in crate::shell) fn drafts_tab(&self, place: &Place) -> bool {
        self.creation
            .tab
            .as_ref()
            .is_some_and(|tab| tab.inline && tab.place() == *place)
            || self
                .creation
                .tab_drafts
                .get(place)
                .is_some_and(|draft| draft.visible)
    }

    pub(in crate::shell) fn close_draft_tab(&mut self, place: &Place) {
        if self.creation.pending() {
            return;
        }
        let open = self
            .creation
            .tab
            .as_ref()
            .is_some_and(|tab| tab.place() == *place);
        if open && self.inline_draft() {
            self.cancel_chat_tab();
            return;
        }
        if open {
            self.leave_tab();
        }
        if let Some(saved) = self.creation.tab_drafts.get_mut(place) {
            saved.visible = false;
        }
    }

    pub(crate) fn inline_draft(&self) -> bool {
        self.page == Page::NewChat && self.creation.inline()
    }

    pub(crate) fn creating_tab(&self) -> bool {
        self.creation.pending()
    }
    pub(in crate::shell) fn park_draft_tab(&mut self) -> bool {
        !self.inline_draft() || (!self.creation.pending() && self.finish_draft(true))
    }

    pub(crate) fn cancel_chat_tab(&mut self) -> bool {
        self.finish_draft(false)
    }

    fn finish_draft(&mut self, keep_open: bool) -> bool {
        if self.creation.pending() {
            return self.creation.tab.is_some();
        }
        let Some(tab) = &mut self.creation.tab else {
            return false;
        };
        tab.inline &= keep_open;
        let (project, session) = (tab.project.clone(), tab.session);
        self.navigate(Page::Session);
        self.leave_tab();
        if let Some((group, index)) = self.find_tab(&project, session) {
            self.open_in_group(group, index);
        }
        true
    }
    pub(super) fn leave_tab(&mut self) {
        let Some(tab) = self.creation.tab.take() else {
            return;
        };
        let place = tab.place();
        let draft = std::mem::replace(&mut self.start_chat, tab.home);
        let saved = if tab.side {
            &mut self.creation.side_drafts
        } else {
            &mut self.creation.tab_drafts
        };
        saved.insert(
            place,
            SavedDraft {
                model: draft,
                visible: tab.inline,
            },
        );
        self.creation.request = Load::Idle;
    }
}
