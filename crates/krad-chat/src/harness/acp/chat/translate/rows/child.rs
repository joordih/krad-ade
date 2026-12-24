use agent_client_protocol_schema::v1::SessionId;
use krad_domain::{ToolCall, ToolKind as ShownKind, ToolOutput};

use super::Rows;
use crate::live::control::LiveEvent;

impl Rows {
    pub(in crate::harness::acp::chat) fn subagent_row(
        &mut self,
        child: &SessionId,
        name: &str,
        summary: &str,
    ) -> Vec<LiveEvent> {
        let id = self.scoped_row_id("subagent", child.0.as_ref());
        let call = ToolCall {
            id: Some(id.clone()),
            name: name.to_owned(),
            kind: ShownKind::Subagent,
            summary: summary.to_owned(),
            edits: Vec::new(),
        };
        self.ensure(id, call)
    }

    pub(in crate::harness::acp::chat) fn child_output(
        &mut self,
        child: &SessionId,
        output: ToolOutput,
    ) -> Vec<LiveEvent> {
        let id = self.scoped_row_id("subagent", child.0.as_ref());
        self.set_output(&id, output, true).into_iter().collect()
    }
}
