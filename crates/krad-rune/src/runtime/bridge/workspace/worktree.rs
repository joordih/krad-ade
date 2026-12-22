use super::super::{Bridge, Request};
use super::folder::{snapshot, MISSING, WAIT};
use crate::runtime::bridge::remove_project::Project;
use crate::{runtime::profile::Environment, ui::Load};
use krad_client::{InProcess, RuntimeClient};
use krad_domain::{EnvironmentData, EnvironmentName};
use krad_protocol::{Command, EventKind, Feed, GitAct, GitCommand, GitOutcome, Reply, RequestId};
use std::{
    path::PathBuf,
    sync::mpsc::{channel, Sender},
    time::{Duration, Instant},
};

const CHECKOUT_TIMEOUT: Duration = Duration::from_secs(120);
const UNAVAILABLE: &str = "Runtime unavailable";

type Opened = Result<(Environment, PathBuf), String>;

pub(in crate::runtime::bridge) enum Checkout {
    Create {
        workspace: String,
        root: PathBuf,
        branch: String,
        reply: Sender<Opened>,
    },
    Remove {
        project: Project,
        reply: Sender<Result<(), String>>,
    },
}

struct Running {
    request: RequestId,
    environment: EnvironmentName,
    job: Checkout,
    since: Instant,
    outcome: Option<GitOutcome>,
}

#[derive(Default)]
pub(in crate::runtime::bridge) struct Pending(Option<Running>);

impl Pending {
    pub(in crate::runtime::bridge) fn start(&mut self, client: &InProcess, job: Checkout) {
        if self.0.is_some() {
            job.fail("A worktree operation is already in progress.".into());
            return;
        }
        match job.submit(client) {
            Ok((request, environment)) => {
                self.0 = Some(Running {
                    request,
                    environment,
                    job,
                    since: Instant::now(),
                    outcome: None,
                });
            }
            Err(error) => {
                job.fail(error);
            }
        }
    }

    pub(in crate::runtime::bridge) fn observe(&mut self, feed: &Feed) {
        let (Some(job), Feed::Event(event)) = (&mut self.0, feed) else {
            return;
        };
        if let EventKind::GitFinished(done) = &event.kind {
            if done.request == job.request && done.environment == job.environment {
                job.outcome = Some(done.outcome.clone());
            }
        }
    }

    pub(in crate::runtime::bridge) fn poll(
        &mut self,
        client: &InProcess,
        cache: &mut Vec<EnvironmentData>,
    ) {
        let Some(job) = self
            .0
            .take_if(|job| job.outcome.is_some() || job.since.elapsed() >= CHECKOUT_TIMEOUT)
        else {
            return;
        };
        let outcome = match job.outcome {
            Some(GitOutcome::Failed { message }) => return job.job.fail(message),
            Some(outcome) => outcome,
            None => {
                return job
                    .job
                    .fail("Git timed out. Reload the workspace before retrying.".into())
            }
        };
        match snapshot(client) {
            Ok(all) => *cache = all,
            Err(error) => return job.job.fail(error),
        }
        let Some(data) = cache.iter().find(|e| e.name == job.environment) else {
            return job.job.fail(MISSING.into());
        };
        match (job.job, outcome) {
            (Checkout::Create { reply, .. }, GitOutcome::Opened { group }) => {
                let result = data
                    .group(group)
                    .map(|g| (Environment::from(data.clone()), g.root.clone()))
                    .ok_or_else(|| MISSING.into());
                let _ = reply.send(result);
            }
            (Checkout::Remove { reply, project }, GitOutcome::Done)
                if data.group(project.group).is_none() =>
            {
                let _ = reply.send(Ok(()));
            }
            (job, _) => {
                job.fail("Could not confirm the worktree change. Reload the workspace.".into());
            }
        }
    }
}

impl Checkout {
    fn fail(self, message: String) {
        match self {
            Self::Create { reply, .. } => {
                let _ = reply.send(Err(message));
            }
            Self::Remove { reply, .. } => {
                let _ = reply.send(Err(message));
            }
        }
    }

    fn submit(&self, client: &InProcess) -> Result<(RequestId, EnvironmentName), String> {
        let all = snapshot(client)?;
        let (environment, group, act) = match self {
            Self::Create {
                workspace,
                root,
                branch,
                ..
            } => {
                let env = all
                    .iter()
                    .find(|env| env.name.as_str() == workspace && env.host.is_local())
                    .ok_or(MISSING)?;
                let source = env.groups.iter().find(|g| g.root == *root).ok_or(MISSING)?;
                if !root.is_absolute() || krad_domain::parse_wsl_path(root).is_some() {
                    return Err("Select a local project.".into());
                }
                (
                    env.name.clone(),
                    source.id,
                    GitAct::CreateWorktree {
                        name: branch.clone(),
                    },
                )
            }
            Self::Remove { project, .. } => (
                project.worktree_source(&all)?,
                project.group,
                GitAct::RemoveWorktree,
            ),
        };
        let command = Command::Git(GitCommand {
            environment: environment.clone(),
            group,
            act,
        });
        let request = client.next_request();
        match client
            .handle()
            .send(request, command)
            .wait_timeout(WAIT)
            .map_err(|e| e.to_string())?
        {
            Reply::Accepted => Ok((request, environment)),
            Reply::Refused { message, .. } => Err(message),
        }
    }
}

impl Bridge {
    pub(crate) fn new_worktree(
        &self,
        workspace: String,
        root: PathBuf,
        branch: &str,
    ) -> Load<(Environment, PathBuf)> {
        let Some(link) = self
            .link
            .as_ref()
            .filter(|_| self.connected() && !self.read_only())
        else {
            return Load::Failed(UNAVAILABLE.into());
        };
        if krad_domain::sanitize_worktree_name(branch).as_deref() != Some(branch) {
            return Load::Failed(
                "Use letters, numbers, periods, hyphens or underscores for the branch.".into(),
            );
        }
        let (reply, result) = channel();
        let job = Checkout::Create {
            workspace,
            root,
            branch: branch.to_owned(),
            reply,
        };
        if link.send.send(Request::Checkout(Box::new(job))).is_err() {
            return Load::Failed(UNAVAILABLE.into());
        }
        Load::Pending(result)
    }
}
