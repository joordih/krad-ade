use crate::agent::AgentState;
use crate::bookmark::ChatBookmarks;
use crate::checkpoint::ChatCheckpoints;
use crate::environment::{EnvironmentData, NodeKind, TerminalNode};
use crate::ids::{GroupId, TerminalId};
use crate::model::ChatChoice;
use crate::text_scale::TextScale;
use crate::usage::ChatUsage;
use crate::view::EnvironmentView;
use crate::written_artifacts::WrittenArtifacts;

impl EnvironmentData {
    pub(super) fn open_node_tab<T>(
        &mut self,
        group: Option<GroupId>,
        title: &str,
        kind: NodeKind,
        tab: T,
        same: impl Fn(&TerminalNode, &T) -> bool,
        attach: impl FnOnce(&mut TerminalNode, T),
    ) -> TerminalId {
        let session = self.session_for(group);
        self.active_session = Some(session);
        self.view = EnvironmentView::Sessions;
        if let Some(id) = self
            .nodes
            .iter()
            .find(|node| same(node, &tab))
            .map(|node| node.id)
        {
            self.reveal_terminal(id);
            return id;
        }
        let id = TerminalId(self.next_id);
        self.next_id += 1;
        let mut node = TerminalNode {
            id,
            title: title.to_owned(),
            state: AgentState::Idle,
            harness: None,
            resume: None,
            group,
            text_scale: TextScale::default(),
            kind,
            file: None,
            extension: None,
            artifact: None,
            bookmarks: ChatBookmarks::default(),
            written_artifacts: WrittenArtifacts::default(),
            usage: ChatUsage::default(),
            checkpoints: ChatCheckpoints::default(),
            choice: ChatChoice::default(),
            cloud: None,
        };
        attach(&mut node, tab);
        self.nodes.push(node);
        self.place_terminal(id, None);
        self.reveal_terminal(id);
        id
    }
}
