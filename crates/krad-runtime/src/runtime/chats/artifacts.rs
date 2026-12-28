use futures::channel::oneshot;
use krad_agents::{Incoming, Request, Response};
use krad_domain::{ArtifactInfo, EnvironmentName, NodeKind, TerminalId};
use krad_protocol::{AgentRef, Answer, ArtifactCommand, ErrorCode, EventKind, Reply, Unreadable};
use krad_store::{ArtifactError, Artifacts};

use crate::jobs::JobDone;
use crate::runtime::workers::working::reply_with;
use crate::runtime::{refused, AnswerSink, Runtime};

const NO_ARTIFACTS: &str = "this runtime keeps no artifacts";
const ONLY_CHATS: &str = "Only a chat can have artifacts";
const CHAT_GONE: &str = "This chat was deleted while its artifact was being saved";
const NO_JOB: &str = "the runtime could not start the artifact job";
const UNSUPPORTED_COMMAND: &str = "this runtime does not know that artifact command";

#[derive(Debug)]
pub(crate) struct ArtifactSaved {
    chat: AgentRef,
    saved: Result<ArtifactInfo, ArtifactError>,
    reply: oneshot::Sender<Response>,
}

fn failed(error: &ArtifactError) -> Response {
    let code = match error {
        ArtifactError::NoArtifact(_) | ArtifactError::NoVersion { .. } => {
            krad_agents::ErrorCode::NotFound
        }
        ArtifactError::Invalid(_) => krad_agents::ErrorCode::BadRequest,
        ArtifactError::Save(_) | ArtifactError::Read(_) | ArtifactError::Delete(_) => {
            krad_agents::ErrorCode::Failed
        }
    };
    Response::error(code, error.to_string())
}

fn carry_out(artifacts: &Artifacts, chat: &AgentRef, request: Request) -> Option<Outcome> {
    let AgentRef {
        environment,
        terminal,
    } = chat;
    Some(match request {
        Request::CreateArtifact { title, files } => {
            Outcome::Saved(artifacts.create(environment, *terminal, title, files))
        }
        Request::UpdateArtifact(change) => {
            Outcome::Saved(artifacts.update(environment, *terminal, &change))
        }
        Request::ReadArtifact { artifact, version } => Outcome::Read(
            artifacts
                .read(environment, *terminal, artifact, version)
                .map_or_else(
                    |error| failed(&error),
                    |content| Response::Artifact(Box::new(content)),
                ),
        ),
        _ => return None,
    })
}

enum Outcome {
    Saved(Result<ArtifactInfo, ArtifactError>),
    Read(Response),
}

impl Runtime {
    fn artifact_chat(&self, from: &krad_agents::Caller) -> Option<AgentRef> {
        let chat = self.asking_agent(from)?;
        self.environments
            .data(&chat.environment)?
            .nodes
            .iter()
            .any(|node| node.id == chat.terminal && node.kind == NodeKind::Chat)
            .then_some(chat)
    }

    pub(in crate::runtime) fn answer_artifact_requests(
        &mut self,
        incoming: Incoming,
    ) -> Option<Incoming> {
        let (Request::CreateArtifact { .. }
        | Request::UpdateArtifact(_)
        | Request::ReadArtifact { .. }) = &incoming.request
        else {
            return Some(incoming);
        };
        let Incoming {
            from,
            request,
            reply,
        } = incoming;
        let Some(artifacts) = self.artifacts.clone() else {
            reply_with(
                reply,
                Response::error(krad_agents::ErrorCode::Unsupported, NO_ARTIFACTS),
            );
            return None;
        };
        let Some(chat) = self.artifact_chat(&from) else {
            reply_with(
                reply,
                Response::error(krad_agents::ErrorCode::Forbidden, ONLY_CHATS),
            );
            return None;
        };
        let started =
            self.jobs
                .run_reporting(move |steps| match carry_out(&artifacts, &chat, request) {
                    Some(Outcome::Saved(saved)) => {
                        steps.report(JobDone::Artifact(ArtifactSaved { chat, saved, reply }));
                    }
                    Some(Outcome::Read(answer)) => reply_with(reply, answer),
                    None => {}
                });
        if let Err(error) = started {
            tracing::warn!(%error, "{NO_JOB}");
        }
        None
    }

    fn keeps_chat(&self, chat: &AgentRef) -> bool {
        self.environments
            .data(&chat.environment)
            .is_none_or(|data| {
                data.archive.holds(chat.terminal)
                    || data.nodes.iter().any(|node| node.id == chat.terminal)
            })
    }

    pub(in crate::runtime) fn artifact_saved(&mut self, done: ArtifactSaved) {
        let ArtifactSaved { chat, saved, reply } = done;
        match saved {
            Ok(_) if !self.keeps_chat(&chat) => {
                self.forget_artifacts(chat.environment, vec![chat.terminal]);
                reply_with(
                    reply,
                    Response::error(krad_agents::ErrorCode::NotFound, CHAT_GONE),
                );
            }
            Ok(artifact) => {
                self.outbox.push(EventKind::ArtifactSaved {
                    chat,
                    artifact: artifact.clone(),
                });
                reply_with(reply, Response::ArtifactSaved(artifact));
            }
            Err(error) => reply_with(reply, failed(&error)),
        }
    }

    pub(in crate::runtime) fn execute_artifact(
        &self,
        command: ArtifactCommand,
        sink: AnswerSink,
    ) -> Reply {
        let Some(artifacts) = self.artifacts.clone() else {
            return refused(ErrorCode::Unavailable, NO_ARTIFACTS);
        };
        match command {
            ArtifactCommand::List { chat } => self.answer_in_job(sink, move || {
                artifacts
                    .list(&chat.environment, chat.terminal)
                    .map_or_else(
                        |error| unreadable(&error),
                        |artifacts| Answer::Artifacts { artifacts },
                    )
            }),
            ArtifactCommand::Read {
                chat,
                artifact,
                version,
            } => self.answer_in_job(sink, move || {
                artifacts
                    .read(&chat.environment, chat.terminal, artifact, version)
                    .map_or_else(
                        |error| unreadable(&error),
                        |content| Answer::Artifact {
                            content: Box::new(content),
                        },
                    )
            }),
            ArtifactCommand::Unknown => refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND),
        }
    }

    pub(in crate::runtime) fn forget_artifacts(
        &self,
        environment: EnvironmentName,
        chats: Vec<TerminalId>,
    ) {
        let Some(artifacts) = self.artifacts.clone().filter(|_| !chats.is_empty()) else {
            return;
        };
        let started = self.jobs.run_reporting(move |_| {
            for chat in chats {
                if let Err(error) = artifacts.forget(&environment, chat) {
                    tracing::warn!(chat = chat.as_u64(), %error, "a chat's artifacts stayed");
                }
            }
        });
        if let Err(error) = started {
            tracing::warn!(%error, "a chat's artifacts could not be forgotten");
        }
    }
}

fn unreadable(error: &ArtifactError) -> Answer {
    tracing::debug!(%error, "an artifact could not be read");
    Answer::Unreadable {
        unreadable: Unreadable::Missing,
    }
}
