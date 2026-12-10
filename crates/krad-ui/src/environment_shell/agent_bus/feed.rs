use krad_domain::agents_api::{ErrorCode, Response};
use krad_domain::{AgentInfo, EnvironmentName, NodeKind, TerminalNode, TerminalState};

use super::super::live_env::LiveEnv;
use super::super::live_terminal::LiveTerminal;
use super::super::EnvironmentShell;

const STREAMED_BY_THE_BUS: &str =
    "The bus streams agent events on its own connection; this request never reaches the app";
const CLIENTS_ONLY_READ: &str =
    "Programs outside the app's terminals can list and watch agents; other requests need a Krad ADE terminal";

pub(super) fn streamed_by_the_bus() -> Response {
    Response::error(ErrorCode::Unsupported, STREAMED_BY_THE_BUS)
}

pub(super) const fn lists_as_agent(node: &TerminalNode) -> bool {
    node.file.is_none() && matches!(node.kind, NodeKind::Terminal | NodeKind::Chat)
}

pub(super) fn client_refusal() -> Response {
    Response::error(ErrorCode::Forbidden, CLIENTS_ONLY_READ)
}

impl EnvironmentShell {
    pub(super) fn agent_info(
        &self,
        env: &EnvironmentName,
        live: &LiveEnv,
        node: &TerminalNode,
    ) -> AgentInfo {
        let session = live.sessions.get(&node.id);
        let chat = self.runs_chat(env, node.id);
        let alive = chat || session.is_some_and(LiveTerminal::is_running);
        AgentInfo {
            environment: Some(env.as_str().to_owned()),
            terminal: node.id.as_u64(),
            title: node.title.clone(),
            group: live.data.group_of(node.id).map(|group| group.name.clone()),
            state: if alive {
                TerminalState::Running(node.state)
            } else {
                TerminalState::Exited
            },
            harness: session.and_then(|session| session.harness).or(node.harness),
            is_self: false,
            program: krad_domain::AgentProgress::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{AgentState, TerminalId};

    fn node(kind: NodeKind) -> TerminalNode {
        TerminalNode {
            id: TerminalId(3),
            title: "Codex · 3".to_owned(),
            state: AgentState::Idle,
            harness: None,
            resume: None,
            group: None,
            text_scale: krad_domain::TextScale::default(),
            kind,
            file: None,
            extension: None,
            artifact: None,
            bookmarks: krad_domain::ChatBookmarks::default(),
            written_artifacts: krad_domain::WrittenArtifacts::default(),
            usage: krad_domain::ChatUsage::default(),
            checkpoints: krad_domain::ChatCheckpoints::default(),
            choice: krad_domain::ChatChoice::default(),
            cloud: None,
        }
    }

    #[test]
    fn terminals_and_chats_list_as_agents_but_files_and_extension_tabs_do_not() {
        assert!(lists_as_agent(&node(NodeKind::Terminal)));
        assert!(lists_as_agent(&node(NodeKind::Chat)));
        assert!(!lists_as_agent(&node(NodeKind::File)));
        assert!(!lists_as_agent(&node(NodeKind::Extension)));
    }

    #[test]
    fn requests_a_client_cannot_make_are_refused_with_stable_codes() {
        assert!(matches!(
            client_refusal(),
            Response::Error(error) if error.code == ErrorCode::Forbidden
        ));
        assert!(matches!(
            streamed_by_the_bus(),
            Response::Error(error) if error.code == ErrorCode::Unsupported
        ));
    }
}
