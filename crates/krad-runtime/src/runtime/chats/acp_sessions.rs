use krad_chat::{acp_delete_session, acp_list_sessions, Runner};
use krad_domain::{
    AcpAgent, AcpAgentId, AcpAgentStart, AgentPreset, EnvironmentName, LiveSession, ResumeCut,
    ResumeId, TerminalId,
};
use krad_protocol::{AcpListing, AgentRef, Answer, ChatOpen, ErrorCode, HarnessSpot, Reply};
use std::path::PathBuf;

use crate::environments::UNKNOWN_ENVIRONMENT;
use crate::jobs::JobDone;
use crate::runtime::{refused, AnswerSink, Runtime};

const CLOUD_ENVIRONMENT_TEXT: &str = "this command is not available for a cloud environment";
const UNKNOWN_AGENT_TEXT: &str = "this runtime has no ACP agent of that id";
const NOT_READY_TEXT: &str = "the agent is not ready on that folder yet";
const IN_USE_TEXT: &str = "A Krad chat still uses this agent session";
pub(super) const DELETING_TEXT: &str = "This agent session is being deleted";
pub(super) const OPEN_IN_USE_TEXT: &str = "A Krad chat already uses this agent session";

struct Site {
    agent: AcpAgent,
    runner: Runner,
    cwd: PathBuf,
}

impl Runtime {
    fn acp_site(
        &mut self,
        environment: &EnvironmentName,
        root: PathBuf,
        agent: AcpAgentId,
    ) -> Result<Site, Reply> {
        if self.runners.own.as_ref() == Some(environment) {
            return Err(refused(ErrorCode::Unsupported, CLOUD_ENVIRONMENT_TEXT));
        }
        let spot = HarnessSpot::at(environment.clone(), Some(root));
        let Some(spotted) = self.spotted(&spot) else {
            return Err(refused(ErrorCode::NotFound, UNKNOWN_ENVIRONMENT));
        };
        let Some(found) = self.settings.current.acp.agent(agent) else {
            return Err(refused(ErrorCode::NotFound, UNKNOWN_AGENT_TEXT));
        };
        let (runner, cwd) = match self.acp_listing_runner(&spotted, &found) {
            Ok(site) => site,
            Err(AcpListing::Waiting) => {
                return Err(refused(ErrorCode::Unavailable, NOT_READY_TEXT))
            }
            Err(AcpListing::Failed { error }) => return Err(refused(ErrorCode::Failed, &error)),
            Err(_) => return Err(refused(ErrorCode::Unavailable, NOT_READY_TEXT)),
        };
        Ok(Site {
            agent: found,
            runner,
            cwd,
        })
    }

    pub(super) fn resume_in_use(
        &self,
        environment: &EnvironmentName,
        agent: AcpAgentId,
        session: &ResumeId,
        except: Option<TerminalId>,
    ) -> bool {
        let except_ref = except.map(|terminal| AgentRef {
            environment: environment.clone(),
            terminal,
        });
        if self
            .chats
            .uses_resume(environment, agent, session, except_ref.as_ref())
        {
            return true;
        }
        let Some(data) = self.environments.data(environment) else {
            return false;
        };
        data.nodes.iter().any(|node| {
            Some(node.id) != except
                && node.harness.and_then(AgentPreset::acp_agent) == Some(agent)
                && node.resume.as_ref() == Some(session)
        }) || data.archive.chats.iter().any(|chat| {
            chat.chat.harness.acp_agent() == Some(agent) && &chat.chat.resume == session
        }) || data
            .archive
            .sessions
            .iter()
            .flat_map(krad_domain::ArchivedSession::all_chats)
            .any(|chat| chat.harness.acp_agent() == Some(agent) && &chat.resume == session)
    }

    fn deletion_refusal(
        &self,
        environment: &EnvironmentName,
        harness: Option<AgentPreset>,
        session: &ResumeId,
    ) -> Option<Reply> {
        let agent = harness?.acp_agent()?;
        self.acp_deletions
            .contains(&(environment.clone(), agent, session.clone()))
            .then(|| refused(ErrorCode::Busy, DELETING_TEXT))
    }

    pub(super) fn open_refusal(&self, chat: &AgentRef, start: &ChatOpen) -> Option<Reply> {
        let harness = Some(start.harness);
        match &start.session {
            LiveSession::Start(_) => None,
            LiveSession::Resume(id) => {
                self.resume_refusal(&chat.environment, Some(chat.terminal), harness, id)
            }
            LiveSession::Fork(id) | LiveSession::Cut(ResumeCut { from: id, .. }) => {
                self.deletion_refusal(&chat.environment, harness, id)
            }
        }
    }

    pub(in crate::runtime) fn resume_refusal(
        &self,
        environment: &EnvironmentName,
        owner: Option<TerminalId>,
        harness: Option<AgentPreset>,
        session: &ResumeId,
    ) -> Option<Reply> {
        if let Some(reply) = self.deletion_refusal(environment, harness, session) {
            return Some(reply);
        }
        let agent = harness?.acp_agent()?;
        if self.resume_in_use(environment, agent, session, owner) {
            return Some(refused(ErrorCode::Busy, OPEN_IN_USE_TEXT));
        }
        None
    }

    pub(super) fn ask_acp_sessions(
        &mut self,
        environment: &EnvironmentName,
        root: PathBuf,
        agent: AcpAgentId,
        sink: AnswerSink,
    ) -> Reply {
        let site = match self.acp_site(environment, root, agent) {
            Ok(site) => site,
            Err(reply) => return reply,
        };
        let secrets = self.secrets.clone();
        let Site {
            agent, runner, cwd, ..
        } = site;
        self.answer_in_job(sink, move || {
            let listed = secrets
                .read_acp_secrets(&agent)
                .map_err(|error| error.to_string())
                .and_then(|secrets| {
                    acp_list_sessions(&runner, &cwd, AcpAgentStart { agent, secrets })
                        .map_err(|error| error.to_string())
                });
            match listed {
                Ok(list) => Answer::AcpSessions(Box::new(list)),
                Err(message) => Answer::Failed {
                    code: ErrorCode::Failed,
                    message,
                },
            }
        })
    }

    pub(super) fn delete_acp_session(
        &mut self,
        environment: &EnvironmentName,
        root: PathBuf,
        agent: AcpAgentId,
        session: ResumeId,
        sink: AnswerSink,
    ) -> Reply {
        if self.runners.own.as_ref() == Some(environment) {
            return refused(ErrorCode::Unsupported, CLOUD_ENVIRONMENT_TEXT);
        }
        if self.environments.host_of(environment).is_none() {
            return refused(ErrorCode::NotFound, UNKNOWN_ENVIRONMENT);
        }
        if self.resume_in_use(environment, agent, &session, None) {
            return refused(ErrorCode::Busy, IN_USE_TEXT);
        }
        let key = (environment.clone(), agent, session.clone());
        if self.acp_deletions.contains(&key) {
            return refused(ErrorCode::Busy, DELETING_TEXT);
        }
        let site = match self.acp_site(environment, root, agent) {
            Ok(site) => site,
            Err(reply) => return reply,
        };
        let secrets = self.secrets.clone();
        let Site {
            agent, runner, cwd, ..
        } = site;
        let environment = environment.clone();
        self.acp_deletions.insert(key.clone());
        let started = self.jobs.run(move || {
            let agent_id = agent.id;
            let deleted = secrets
                .read_acp_secrets(&agent)
                .map_err(|error| error.to_string())
                .and_then(|secrets| {
                    acp_delete_session(&runner, &cwd, AcpAgentStart { agent, secrets }, &session)
                        .map_err(|error| error.to_string())
                });
            let answer = match deleted {
                Ok(()) => Answer::Done,
                Err(message) => Answer::Failed {
                    code: ErrorCode::Failed,
                    message,
                },
            };
            JobDone::AcpSessionDeleted {
                environment,
                agent: agent_id,
                session,
                answer: Box::new(answer),
                sink,
            }
        });
        match started {
            Ok(()) => Reply::Accepted,
            Err(error) => {
                self.acp_deletions.remove(&key);
                refused(ErrorCode::Unavailable, &error.to_string())
            }
        }
    }
}
