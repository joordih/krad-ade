use krad_chat::LiveSession;
use krad_domain::{EnvironmentName, GroupId, NodeEdit, NodePlace, SessionId, TerminalId};
use krad_protocol::{CarriedConversation, CloudChatStart};

use crate::chats::{ChatBrief, ChatRole, ChatStart};
use crate::runtime::workers::working::agent;
use crate::runtime::Runtime;
use crate::workers::worker_node;

pub(in crate::runtime) fn carried_start(start: CloudChatStart) -> ChatStart {
    let session = match start.conversation {
        CarriedConversation::Fresh(resume) => LiveSession::Start(resume),
        CarriedConversation::Forked(resume) => LiveSession::Fork(resume),
    };
    ChatStart {
        harness: start.harness,
        brief: ChatBrief {
            role: ChatRole::Agent,
            ..ChatBrief::default()
        },
        prepared: None,
        session,
        messages: Vec::new(),
        queued: start.prompts,
        notices: Vec::new(),
    }
}

impl Runtime {
    pub(in crate::runtime) fn open_carried_chats(
        &mut self,
        (environment, session, group): (&EnvironmentName, SessionId, GroupId),
        starts: &[CloudChatStart],
    ) {
        for start in starts {
            if self
                .open_carried_chat((environment, session, group), start)
                .is_none()
            {
                tracing::warn!(session = session.as_u64(), "a carried chat could not open");
            }
        }
    }

    fn open_carried_chat(
        &mut self,
        (environment, session, group): (&EnvironmentName, SessionId, GroupId),
        start: &CloudChatStart,
    ) -> Option<TerminalId> {
        let terminal = TerminalId(self.environments.data(environment)?.next_id);
        let label = self.settings.current.acp.harness_name(start.harness);
        let node = worker_node(terminal, &label, start.harness, Some(group));
        let placed = NodeEdit::Open {
            node: Box::new(node),
            place: NodePlace::Tab { anchor: None },
        };
        self.environments
            .edit(environment.clone(), &placed.into(), None, &mut self.outbox);
        let in_session = self
            .environments
            .data(environment)
            .and_then(|data| data.session_of(terminal))
            == Some(session);
        if !in_session {
            return None;
        }
        self.open_chat(&agent(environment, terminal), carried_start(start.clone()));
        Some(terminal)
    }
}
