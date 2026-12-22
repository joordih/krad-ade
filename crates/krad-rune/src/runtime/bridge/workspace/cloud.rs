pub(crate) mod transfer;
use super::super::{workspace, Bridge, Request};
use crate::{runtime::profile::Group, ui::Load};
use krad_client::{InProcess, RuntimeClient};
use krad_domain::{
    CloudPlacement, CloudRunner, EnvironmentData, EnvironmentName, GroupId, SessionId,
};
use krad_protocol::{CloudCommand, CloudNews, Command, EventKind, Feed, Reply, RequestId, Scope};
use std::{
    path::PathBuf,
    sync::mpsc::{channel, Sender},
    time::{Duration, Instant},
};

const CHANGED: &str = "The cloud session or runner changed. Open the command again.";
const TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Push,
    Open,
    Bring,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) environment: EnvironmentName,
    pub(crate) group: GroupId,
    pub(crate) root: PathBuf,
    pub(crate) session: SessionId,
    pub(crate) placement: CloudPlacement,
    pub(crate) runner: CloudRunner,
}

pub(crate) struct Report {
    pub(crate) message: String,
    pub(crate) group: Option<Group>,
}

pub(in crate::runtime::bridge) struct Job {
    target: Target,
    action: Action,
    reply: Sender<Result<Report, String>>,
}

impl Bridge {
    pub(crate) fn cloud_action(&self, target: Target, action: Action) -> Load<Report> {
        let (reply, result) = channel();
        let job = Job {
            target,
            action,
            reply,
        };
        if self.connected()
            && !self.read_only()
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(Request::Cloud(Box::new(job))).is_ok())
        {
            Load::Pending(result)
        } else {
            Load::Failed("Runtime unavailable".into())
        }
    }
}

impl Target {
    fn check(
        &self,
        data: &EnvironmentData,
        settings: &krad_domain::Settings,
    ) -> Result<(), String> {
        if data.name != self.environment
            || !data.host.is_local()
            || data.group(self.group).is_none_or(|g| g.root != self.root)
            || !data.session(self.session).is_some_and(|s| {
                s.group == Some(self.group) && s.cloud.as_ref() == Some(&self.placement)
            })
            || settings.cloud.find(self.placement.runner) != Some(&self.runner)
        {
            return Err(CHANGED.into());
        }
        Ok(())
    }

    fn command(&self, action: Action) -> CloudCommand {
        let environment = self.environment.clone();
        let session = self.session;
        match action {
            Action::Push => CloudCommand::Push {
                environment,
                session,
            },
            Action::Open => CloudCommand::OpenRequest {
                environment,
                session,
            },
            Action::Bring => CloudCommand::BringHome {
                environment,
                session,
            },
        }
    }

    fn submit(&self, client: &InProcess, action: Action) -> Result<RequestId, String> {
        let handle = client.handle();
        let state = handle
            .snapshot(Scope::Runtime)
            .wait_timeout(workspace::WAIT)
            .map_err(|e| e.to_string())?;
        let data = state
            .environments
            .iter()
            .find(|e| e.name == self.environment)
            .ok_or(CHANGED)?;
        self.check(data, &state.settings)?;
        let request = client.next_request();
        match handle
            .send(request, Command::Cloud(self.command(action)))
            .wait_timeout(workspace::WAIT)
            .map_err(|e| e.to_string())?
        {
            Reply::Accepted => Ok(request),
            Reply::Refused { message, .. } => Err(message),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Submitted,
    Connecting,
    Retry,
    Resubmitted,
    Running,
}

struct Running {
    job: Job,
    request: RequestId,
    since: Instant,
    group: Option<GroupId>,
    outcome: Option<Result<String, String>>,
    phase: Phase,
}

#[derive(Default)]
pub(in crate::runtime::bridge) struct Pending(Option<Running>);

impl Pending {
    pub(in crate::runtime::bridge) fn busy(&self) -> bool {
        self.0.is_some()
    }
    pub(in crate::runtime::bridge) fn start(
        &mut self,
        client: &InProcess,
        job: Job,
        other_busy: bool,
    ) {
        if other_busy || self.busy() {
            let _ = job
                .reply
                .send(Err("Another cloud operation is running.".into()));
            return;
        }
        match job.target.submit(client, job.action) {
            Ok(request) => {
                self.0 = Some(Running {
                    job,
                    request,
                    since: Instant::now(),
                    group: None,
                    outcome: None,
                    phase: Phase::Submitted,
                });
            }
            Err(error) => {
                let _ = job.reply.send(Err(error));
            }
        }
    }

    pub(in crate::runtime::bridge) fn observe(&mut self, feed: &Feed) {
        let (Some(run), Feed::Event(event)) = (&mut self.0, feed) else {
            return;
        };
        run.observe(&event.kind);
    }

    pub(in crate::runtime::bridge) fn poll(
        &mut self,
        client: &InProcess,
        cache: &mut Vec<EnvironmentData>,
    ) {
        if let Some(run) = &mut self.0 {
            if run.phase == Phase::Retry && run.since.elapsed() < TIMEOUT && run.outcome.is_none() {
                match run.job.target.submit(client, run.job.action) {
                    Ok(request) => {
                        run.request = request;
                        run.phase = Phase::Resubmitted;
                    }
                    Err(error) => run.outcome = Some(Err(error)),
                }
            }
        }
        let Some(mut run) = self
            .0
            .take_if(|r| r.outcome.is_some() || r.since.elapsed() >= TIMEOUT)
        else {
            return;
        };
        let result = run
            .outcome
            .take()
            .unwrap_or_else(|| {
                Err("No confirmation received. Check the branch before retrying.".into())
            })
            .and_then(|message| {
                let group = run
                    .group
                    .map(|id| {
                        *cache = workspace::snapshot(client)?;
                        let data = cache
                            .iter()
                            .find(|d| d.name == run.job.target.environment)
                            .ok_or(CHANGED)?;
                        let g = data.group(id).ok_or(CHANGED)?;
                        Ok::<_, String>(Group {
                            id: Some(g.id),
                            name: g.name.clone(),
                            root: g.root.clone(),
                            worktree: g.worktree.clone(),
                            ..Group::default()
                        })
                    })
                    .transpose()?;
                Ok(Report { message, group })
            });
        let _ = run.job.reply.send(result);
    }
}

impl Running {
    fn observe(&mut self, kind: &EventKind) {
        use krad_domain::RunnerState;
        match kind {
            EventKind::RunnerChanged(shown)
                if shown.runner == self.job.target.runner.id
                    && self.phase == Phase::Connecting
                    && self.outcome.is_none() =>
            {
                match &shown.state {
                    state if state.is_ready() => self.phase = Phase::Retry,
                    RunnerState::Failed { reason } => self.outcome = Some(Err(reason.clone())),
                    _ => {}
                }
            }
            EventKind::EnvironmentChanged {
                environment,
                changes,
                answers: Some(id),
            } if *id == self.request
                && *environment == self.job.target.environment
                && self.job.action == Action::Bring =>
            {
                for change in changes {
                    if let krad_domain::EnvironmentChange::Group { group, .. } = change {
                        self.group = Some(group.id);
                    }
                }
            }
            EventKind::CloudNews(news) if self.outcome.is_none() => self.news(news),
            _ => {}
        }
    }

    fn news(&mut self, news: &CloudNews) {
        let action = self.job.action;
        let expected = &self.job.target.placement.branch;
        self.outcome = Some(match news {
            CloudNews::Pushing if action == Action::Push => {
                self.phase = Phase::Running;
                return;
            }
            CloudNews::Opening if action == Action::Open => {
                self.phase = Phase::Running;
                return;
            }
            CloudNews::Bringing if action == Action::Bring => {
                self.phase = Phase::Running;
                return;
            }
            CloudNews::Pushed { branch }
                if self.phase == Phase::Running && action == Action::Push && branch == expected =>
            {
                Ok(format!("Pushed {branch} to origin."))
            }
            CloudNews::RequestOpened { url }
                if self.phase == Phase::Running && action == Action::Open =>
            {
                Ok(format!("Pull request opened · {url}"))
            }
            CloudNews::BroughtHome { branch }
                if self.phase == Phase::Running
                    && action == Action::Bring
                    && branch == expected =>
            {
                Ok(format!("Local worktree ready for {branch}."))
            }
            CloudNews::RunnerNotReady if self.phase == Phase::Submitted => {
                self.phase = Phase::Connecting;
                return;
            }
            CloudNews::RunnerNotReady if self.phase == Phase::Resubmitted => {
                Err("The runner is not ready. Check its connection and try again.".into())
            }
            CloudNews::NoRepo => {
                Err("The local Git repository is unavailable. Refresh the workspace.".into())
            }
            CloudNews::NoSession | CloudNews::NotCloud => Err(CHANGED.into()),
            CloudNews::ResultFailed { error } if self.phase == Phase::Running => Err(error.clone()),
            _ => return,
        });
    }
}

#[cfg(test)]
mod tests;
