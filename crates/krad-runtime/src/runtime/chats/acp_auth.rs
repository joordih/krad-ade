use krad_chat::{acp_auth_status, acp_logout, AcpAuthInfo, Runner};
use krad_domain::{
    AcpAgent, AcpAgentId, AcpAgentStart, AgentPreset, Host, ManagedAdapter, NpmPackage,
};
use krad_protocol::{
    AcpAuthListing, AcpAuthShown, Answer, ErrorCode, EventKind, HarnessSpot, Reply,
};
use std::path::PathBuf;

use crate::environments::UNKNOWN_ENVIRONMENT;
use crate::harnesses::adapters::{installed_program, kept_package};
use crate::harnesses::sites::HarnessHere;
use crate::jobs::JobDone;
use crate::runtime::hosts::harness_spots::Spotted;
use crate::runtime::{refused, AnswerSink, Runtime};

const CLOUD_ENVIRONMENT_TEXT: &str = "this command is not available for a cloud environment";
const UNKNOWN_AGENT_TEXT: &str = "this runtime has no ACP agent of that id";
const LOGOUT_FAILED_TEXT: &str = "could not sign out";
const NOT_INSTALLED_TEXT: &str = "the agent is not installed";

#[derive(Debug)]
pub(crate) struct AcpAuthDone {
    pub(crate) host: Host,
    pub(crate) agent: AcpAgentId,
    pub(crate) listing: AcpAuthListing,
    pub(crate) answer: Box<Answer>,
    pub(crate) sink: AnswerSink,
    pub(crate) drop_offers: bool,
}

struct AuthSite {
    agent: AcpAgent,
    host: Host,
    place: AuthPlace,
}

enum AuthPlace {
    At(Runner, PathBuf),
    Kept(NpmPackage, PathBuf),
    Missing,
}

impl AuthPlace {
    fn find(self, agent: &AcpAgent) -> Option<(Runner, PathBuf)> {
        match self {
            Self::At(runner, cwd) => Some((runner, cwd)),
            Self::Kept(package, cwd) => {
                installed_program(agent, package).map(|program| (Runner::Native(program), cwd))
            }
            Self::Missing => None,
        }
    }
}

fn listing_of(info: AcpAuthInfo) -> AcpAuthListing {
    AcpAuthListing::Read {
        status: info.status,
        can_logout: info.can_logout,
    }
}

impl Runtime {
    fn auth_place(&self, spotted: &Spotted, agent: &AcpAgent) -> AuthPlace {
        let Some(package) = kept_package(agent.id, &spotted.link, spotted.root.as_deref()) else {
            let here = HarnessHere {
                link: &spotted.link,
                root: spotted.root.as_deref(),
                host_agents: self.host_agents(spotted),
            };
            return here
                .runner(AgentPreset::Acp(agent.id), agent.program.clone())
                .map_or(AuthPlace::Missing, |(runner, cwd)| {
                    AuthPlace::At(runner, cwd)
                });
        };
        let cwd = spotted
            .root
            .clone()
            .or_else(|| spotted.home())
            .unwrap_or_default();
        match self.adapters.state(agent.id) {
            Some(ManagedAdapter::Ready { program, .. }) => {
                AuthPlace::At(Runner::Native(program.clone()), cwd)
            }
            Some(ManagedAdapter::Installing) => AuthPlace::Missing,
            _ => AuthPlace::Kept(package, cwd),
        }
    }

    fn acp_auth_site(&mut self, spot: &HarnessSpot, agent: AcpAgentId) -> Result<AuthSite, Reply> {
        if let Some(environment) = &spot.environment {
            if self.runners.own.as_ref() == Some(environment) {
                return Err(refused(ErrorCode::Unsupported, CLOUD_ENVIRONMENT_TEXT));
            }
            if self.environments.host_of(environment).is_none() {
                return Err(refused(ErrorCode::NotFound, UNKNOWN_ENVIRONMENT));
            }
        }
        let Some(spotted) = self.spotted(spot) else {
            return Err(refused(ErrorCode::NotFound, UNKNOWN_ENVIRONMENT));
        };
        let Some(found) = self.settings.current.acp.agent(agent) else {
            return Err(refused(ErrorCode::NotFound, UNKNOWN_AGENT_TEXT));
        };
        let host = spotted.link.host();
        let place = self.auth_place(&spotted, &found);
        Ok(AuthSite {
            agent: found,
            host,
            place,
        })
    }

    pub(super) fn ask_acp_auth_status(
        &mut self,
        spot: &HarnessSpot,
        agent: AcpAgentId,
        sink: AnswerSink,
    ) -> Reply {
        let AuthSite {
            agent: found,
            host,
            place,
        } = match self.acp_auth_site(spot, agent) {
            Ok(site) => site,
            Err(reply) => return reply,
        };
        let secrets = self.secrets.clone();
        let started = self.jobs.run(move || {
            let id = found.id;
            let (listing, answer) = match place.find(&found) {
                None => (
                    AcpAuthListing::NotInstalled,
                    Answer::AcpAuth(Box::new(AcpAuthListing::NotInstalled)),
                ),
                Some((runner, cwd)) => {
                    let read = secrets
                        .read_acp_secrets(&found)
                        .map_err(|error| error.to_string())
                        .and_then(|secrets| {
                            acp_auth_status(
                                &runner,
                                &cwd,
                                AcpAgentStart {
                                    agent: found,
                                    secrets,
                                },
                            )
                            .map_err(|error| error.to_string())
                        });
                    match read {
                        Ok(info) => {
                            let listing = listing_of(info);
                            (listing.clone(), Answer::AcpAuth(Box::new(listing)))
                        }
                        Err(error) => (
                            AcpAuthListing::Failed {
                                error: error.clone(),
                            },
                            Answer::Failed {
                                code: ErrorCode::Failed,
                                message: error,
                            },
                        ),
                    }
                }
            };
            JobDone::AcpAuthDone(AcpAuthDone {
                host,
                agent: id,
                listing,
                answer: Box::new(answer),
                sink,
                drop_offers: false,
            })
        });
        match started {
            Ok(()) => Reply::Accepted,
            Err(error) => refused(ErrorCode::Unavailable, &error.to_string()),
        }
    }

    pub(super) fn logout_acp(
        &mut self,
        spot: &HarnessSpot,
        agent: AcpAgentId,
        sink: AnswerSink,
    ) -> Reply {
        let AuthSite {
            agent: found,
            host,
            place,
        } = match self.acp_auth_site(spot, agent) {
            Ok(site) => site,
            Err(reply) => return reply,
        };
        let secrets = self.secrets.clone();
        let started = self.jobs.run(move || {
            let id = found.id;
            let (listing, answer, drop_offers) = match place.find(&found) {
                None => (
                    AcpAuthListing::NotInstalled,
                    Answer::Failed {
                        code: ErrorCode::Unavailable,
                        message: NOT_INSTALLED_TEXT.to_owned(),
                    },
                    false,
                ),
                Some((runner, cwd)) => {
                    let read = secrets
                        .read_acp_secrets(&found)
                        .map_err(|error| error.to_string())
                        .and_then(|secrets| {
                            acp_logout(
                                &runner,
                                &cwd,
                                AcpAgentStart {
                                    agent: found,
                                    secrets,
                                },
                            )
                            .map_err(|error| error.to_string())
                        });
                    match read {
                        Ok(info) => (listing_of(info), Answer::Done, true),
                        Err(error) => (
                            AcpAuthListing::Failed {
                                error: format!("{LOGOUT_FAILED_TEXT}: {error}"),
                            },
                            Answer::Failed {
                                code: ErrorCode::Failed,
                                message: error,
                            },
                            false,
                        ),
                    }
                }
            };
            JobDone::AcpAuthDone(AcpAuthDone {
                host,
                agent: id,
                listing,
                answer: Box::new(answer),
                sink,
                drop_offers,
            })
        });
        match started {
            Ok(()) => Reply::Accepted,
            Err(error) => refused(ErrorCode::Unavailable, &error.to_string()),
        }
    }

    pub(in crate::runtime) fn acp_auth_done(&mut self, done: AcpAuthDone) {
        let AcpAuthDone {
            host,
            agent,
            listing,
            answer,
            sink,
            drop_offers,
        } = done;
        if drop_offers {
            self.models.drop_acp_offers(&host, agent, &mut self.outbox);
        }
        self.outbox.push(EventKind::AcpAuth(AcpAuthShown {
            host,
            agent,
            auth: listing,
        }));
        sink.deliver(*answer);
    }
}
