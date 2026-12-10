use krad_agents::{Incoming, Request, Response};
use krad_domain::{ChatTurn, NodeEdit, NodeField};
use krad_protocol::{AgentRef, ArtifactChanged, ArtifactCommand, ErrorCode, EventKind, Reply};

use super::working::reply_with;
use super::{refused, AnswerSink, Runtime, UNSUPPORTED_COMMAND};
use crate::artifacts::{changed_by, shown, tool_answer, GroupImages};
use crate::jobs::JobDone;

const ARTIFACTS_OFF: &str = "Artifacts are turned off in Settings";
const NO_ARTIFACT_STORE: &str = "this runtime keeps no artifacts";

impl Runtime {
    pub(super) fn answer_artifact_requests(&mut self, incoming: Incoming) -> Option<Incoming> {
        let Incoming {
            from,
            request,
            reply,
        } = incoming;
        let Request::Artifact { name, arguments } = request else {
            return Some(Incoming {
                from,
                request,
                reply,
            });
        };
        let Some(handler) = self.artifacts.handler(&self.settings.current) else {
            reply_with(
                reply,
                Response::error(krad_agents::ErrorCode::Unsupported, ARTIFACTS_OFF),
            );
            return None;
        };
        let chat = self
            .caller_terminal(&from)
            .map(|(environment, terminal)| AgentRef {
                environment,
                terminal,
            });
        let turn = chat.as_ref().and_then(|chat| self.chats.current_turn(chat));
        let started = self.jobs.run(move || {
            let outcome = handler.handle_tool_call(&name, arguments);
            let changed = changed_by(&name, &outcome, handler.store().as_ref(), chat);
            reply_with(reply, Response::Artifact(tool_answer(&outcome)));
            JobDone::Artifact { changed, turn }
        });
        if let Err(error) = started {
            tracing::warn!(%error, "the artifact job did not start");
        }
        None
    }

    pub(super) fn execute_artifact(&self, command: ArtifactCommand, sink: AnswerSink) -> Reply {
        let ArtifactCommand::Read {
            artifact,
            version,
            chat,
        } = command
        else {
            return refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND);
        };
        let Some(store) = self.artifacts.store() else {
            return refused(ErrorCode::Unavailable, NO_ARTIFACT_STORE);
        };
        let group = chat.as_ref().and_then(|chat| self.group_images(chat));
        self.answer_in_job(sink, move || {
            shown(store.as_ref(), &artifact, version, group.as_ref())
        })
    }

    fn group_images(&self, chat: &AgentRef) -> Option<GroupImages> {
        let data = self.environments.data(&chat.environment)?;
        let root = data.group_of(chat.terminal)?.root.clone();
        let link = self.hosts.link(&data.host);
        Some(GroupImages::new(link, root))
    }

    pub(super) fn artifact_done(
        &mut self,
        changed: Option<ArtifactChanged>,
        turn: Option<ChatTurn>,
    ) {
        let Some(changed) = changed else {
            return;
        };
        if let (Some(chat), Some(turn)) = (&changed.chat, turn) {
            self.record_artifact(chat, &changed, turn);
        }
        self.outbox.push(EventKind::ArtifactChanged(changed));
    }

    fn record_artifact(&mut self, chat: &AgentRef, changed: &ArtifactChanged, turn: ChatTurn) {
        let Some(mut written) = self
            .environments
            .data(&chat.environment)
            .and_then(|data| data.nodes.iter().find(|node| node.id == chat.terminal))
            .map(|node| node.written_artifacts.clone())
        else {
            return;
        };
        written.record(turn, &changed.artifact, changed.version);
        let edit = NodeEdit::Set {
            terminal: chat.terminal,
            field: NodeField::WrittenArtifacts(written),
        };
        self.environments.edit(
            chat.environment.clone(),
            &edit.into(),
            None,
            &mut self.outbox,
        );
    }
}
