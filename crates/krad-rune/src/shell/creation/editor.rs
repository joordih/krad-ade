use super::{start_chat, Load, Model, Page, Tx};
impl Model {
    pub(in crate::shell) fn editor_chat_target(&self) -> Option<krad_domain::SessionId> {
        if self.page != Page::Editor
            || !self.can_create_chat()
            || self.bridge.read_only()
            || self.creation.pending()
        {
            return None;
        }
        let s = self.group()?.sessions.get(self.selected()?)?;
        if self.moving_session(s.id)
            || s.placement.is_some()
            || s.panes.iter().any(|pane| pane.cloud)
        {
            return None;
        }
        s.id
    }

    pub(crate) fn add_editor_chat(&mut self, agent: Option<krad_domain::AgentPreset>, tx: &mut Tx) {
        let Some(id) = self.editor_chat_target() else {
            return;
        };
        if self.editor.chat_target != Some(id) {
            return;
        }
        let Some((workspace, root)) = self.target() else {
            return;
        };
        self.cancel_switch();
        let mut defaults = start_chat::Model::default();
        if let Some(agent) = agent {
            defaults.follow_chat(agent, None);
        } else if let Some((agent, model)) = self
            .chat_key()
            .and_then(|key| self.bridge.current_model(&key))
        {
            defaults.follow_chat(agent, model);
        }
        self.bridge
            .sync_workspace_defaults(&workspace, &mut defaults);
        let (offers, _) = self.bridge.workspace_models(&workspace, defaults.harness);
        let choice = defaults.chat_choice(offers);
        self.creation.editor_source = Some((id, self.chat_key()));
        self.creation.editor_request =
            self.bridge
                .add_chat(workspace, root, id, defaults.harness, choice, None);
        self.menu = crate::shell::Menu::Closed;
        tx.request_poll();
    }

    pub(in crate::shell) fn editor_chat_problem(&self) -> Option<&str> {
        match &self.creation.editor_request {
            Load::Failed(message) if self.same_editor_chat() => Some(message),
            _ => None,
        }
    }

    fn same_editor_chat(&self) -> bool {
        self.page == Page::Editor
            && self
                .creation
                .editor_source
                .as_ref()
                .is_some_and(|(id, source)| {
                    self.selected()
                        .and_then(|i| self.group()?.sessions.get(i)?.id)
                        == Some(*id)
                        && self.chat_key().as_ref() == source.as_ref()
                })
    }

    pub(super) fn finish_editor_chat(&mut self, tx: &mut Tx) {
        if !matches!(self.creation.editor_request, Load::Ready(_)) {
            return;
        }
        let Load::Ready(created) = std::mem::take(&mut self.creation.editor_request) else {
            return;
        };
        let Some(session) = created.session else {
            return;
        };
        let active = self.same_editor_chat();
        let Some((project, pane)) = self.insert_tab(&created, session) else {
            self.creation.editor_request =
                Load::Failed("Chat created. Reload the workspace to see it.".into());
            return;
        };
        if active && self.target().as_ref() == Some(&project) {
            self.detail.select_pane(pane);
            tx.focus("chat-draft", false);
        }
    }
}
