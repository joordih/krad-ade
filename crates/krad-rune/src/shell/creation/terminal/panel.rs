use super::{Model, Page};
use rune::Tx;

impl Model {
    pub(in crate::shell) fn ensure_terminals(&mut self, tx: &mut Tx) -> bool {
        self.ensure_editor_terminal(tx) | self.ensure_panel_terminal(tx)
    }

    fn ensure_panel_terminal(&mut self, tx: &mut Tx) -> bool {
        if self.page != Page::Session
            || !self
                .detail
                .showing_terminal(self.session_room(self.window_width))
        {
            self.creation.viewed_panel = None;
            return false;
        }
        if self.creation.pending() || self.creation.terminal.opening.is_some() {
            return false;
        }
        let Some(session) = self.shell_session() else {
            return false;
        };
        let (Some(id), Some(project)) = (session.id, self.target()) else {
            return false;
        };
        let is_split = self.detail.split_index(session).is_some();
        let viewed = Some((project, id));
        if self.creation.viewed_panel == viewed {
            return false;
        }
        self.creation.viewed_panel = viewed;
        if is_split || !self.can_open_editor_terminal() {
            return false;
        }
        self.open_editor_terminal(tx);
        self.creation.terminal.automatic = true;
        true
    }
}
