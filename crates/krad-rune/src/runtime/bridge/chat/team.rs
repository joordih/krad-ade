use super::super::{workspace, Bridge, Request, Update};
use crate::{runtime::profile::Group, ui::Load};
use krad_domain::EnvironmentData;
use krad_protocol::{AgentRef, Reply};
use krad_runtime::TeamRequest;
use std::sync::mpsc::{channel, Sender};

pub(in crate::runtime::bridge) enum Job {
    Start(Box<TeamRequest>),
    Worker(AgentRef, Sender<Result<Group, String>>),
}

impl Bridge {
    pub(crate) fn launch_team(&self, request: TeamRequest) -> bool {
        self.connected
            && !self.read_only()
            && self.active.as_ref() == Some(&request.chat)
            && self.attaching(&request.chat) == 0
            && self.link.as_ref().is_some_and(|link| {
                link.send
                    .send(Request::Team(Job::Start(Box::new(request))))
                    .is_ok()
            })
    }
    pub(crate) fn team_worker(&self, worker: AgentRef) -> Load<Group> {
        let (reply, rx) = channel();
        if self.link.as_ref().is_some_and(|link| {
            link.send
                .send(Request::Team(Job::Worker(worker, reply)))
                .is_ok()
        }) {
            Load::Pending(rx)
        } else {
            Load::Failed("Runtime unavailable".into())
        }
    }
}

impl Job {
    pub(in crate::runtime::bridge) fn run(
        self,
        client: &krad_client::InProcess,
        cache: &mut Vec<EnvironmentData>,
        emit: &impl Fn(Update),
    ) {
        match self {
            Self::Start(request) => {
                let chat = request.chat.clone();
                let result = match client
                    .handle()
                    .orchestrate(*request)
                    .wait_timeout(workspace::WAIT)
                {
                    Ok(Reply::Accepted) => Ok(()),
                    Ok(Reply::Refused { message, .. }) => Err(message),
                    Err(error) => Err(error.to_string()),
                };
                emit(Update::Delivered(chat, result));
            }
            Self::Worker(worker, reply) => {
                let result = workspace::snapshot(client).and_then(|data| {
                    *cache = data;
                    read_worker(cache, &worker).ok_or_else(|| "Worker unavailable".to_owned())
                });
                let _ = reply.send(result);
            }
        }
    }
}

fn read_worker(cache: &[EnvironmentData], worker: &AgentRef) -> Option<Group> {
    let env = cache.iter().find(|e| e.name == worker.environment)?;
    let session = env.session(env.session_of(worker.terminal)?)?;
    let project = env.group(session.group?)?;
    let mut group = Group {
        id: Some(project.id),
        root: project.root.clone(),
        ..Group::default()
    };
    group.read_session(env, session);
    Some(group)
}
