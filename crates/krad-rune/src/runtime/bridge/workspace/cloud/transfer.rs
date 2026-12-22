use super::{workspace, Bridge, Request, CHANGED, TIMEOUT};
use crate::{
    runtime::profile::{Group, Session},
    ui::Load,
};
use krad_client::{InProcess, RuntimeClient};
use krad_domain::{
    CloudRunner, EnvironmentChange, EnvironmentData, EnvironmentName, GroupId, SessionId,
    TerminalId,
};
use krad_protocol::{
    CloudCommand, CloudDraftId, CloudNews, CloudReach, Command, EventKind, Feed, PatchAnswer,
    Reply, RequestId, Scope,
};
use std::{
    path::PathBuf,
    sync::mpsc::{channel, Receiver, Sender, TryRecvError},
    time::Instant,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Create,
    Move,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Destination {
    pub(crate) environment: EnvironmentName,
    pub(crate) group: GroupId,
    pub(crate) root: PathBuf,
    pub(crate) runner: CloudRunner,
    pub(crate) source: Option<(SessionId, String, Vec<TerminalId>)>,
}

pub(crate) struct Opened {
    pub(crate) session: Session,
    pub(crate) warning: Option<String>,
}

pub(crate) type Question = Sender<PatchAnswer>;

pub(in crate::runtime::bridge) struct Job {
    target: Destination,
    reply: Sender<Result<Opened, String>>,
    ask: Sender<Question>,
}

impl Bridge {
    pub(crate) fn transfer(&self, target: Destination, ask: Sender<Question>) -> Load<Opened> {
        let (reply, result) = channel();
        let job = Job { target, reply, ask };
        if self.connected()
            && !self.read_only()
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(Request::Transfer(Box::new(job))).is_ok())
        {
            Load::Pending(result)
        } else {
            Load::Failed("Runtime unavailable".into())
        }
    }
}

impl Destination {
    fn check(&self, client: &InProcess) -> Result<(), String> {
        let state = client
            .handle()
            .snapshot(Scope::Runtime)
            .wait_timeout(workspace::WAIT)
            .map_err(|e| e.to_string())?;
        let data = state
            .environments
            .iter()
            .find(|e| e.name == self.environment)
            .ok_or(CHANGED)?;
        if !data.host.is_local()
            || data.group(self.group).is_none_or(|g| g.root != self.root)
            || state.settings.cloud.find(self.runner.id) != Some(&self.runner)
        {
            return Err(CHANGED.into());
        }
        if let Some((id, name, panes)) = &self.source {
            let session = data.session(*id).ok_or(CHANGED)?;
            if session.cloud.is_some()
                || session.group != Some(self.group)
                || session.name != *name
                || session.tiles().ne(panes.iter().copied())
            {
                return Err(CHANGED.into());
            }
        }
        Ok(())
    }

    fn command(&self) -> CloudCommand {
        let environment = self.environment.clone();
        let runner = self.runner.id;
        match &self.source {
            None => CloudCommand::Create {
                environment,
                runner,
                group: self.group,
                reach: CloudReach::ProcessWire,
                first: None,
            },
            Some((session, ..)) => CloudCommand::Send {
                environment,
                runner,
                session: *session,
                prompt: None,
            },
        }
    }

    fn opened(&self, cache: &[EnvironmentData], id: SessionId) -> Result<Session, String> {
        let data = cache
            .iter()
            .find(|e| e.name == self.environment)
            .ok_or(CHANGED)?;
        let session = data
            .session(id)
            .filter(|s| {
                s.group == Some(self.group)
                    && s.cloud.as_ref().is_some_and(|c| c.runner == self.runner.id)
            })
            .ok_or(CHANGED)?;
        let mut group = Group {
            root: self.root.clone(),
            ..Group::default()
        };
        group.read_session(data, session);
        group.sessions.pop().ok_or_else(|| CHANGED.into())
    }
}

fn send(client: &InProcess, command: CloudCommand) -> Result<RequestId, String> {
    let id = client.next_request();
    match client
        .handle()
        .send(id, Command::Cloud(command))
        .wait_timeout(workspace::WAIT)
        .map_err(|e| e.to_string())?
    {
        Reply::Accepted => Ok(id),
        Reply::Refused { message, .. } => Err(message),
    }
}

struct Transfer {
    job: Job,
    request: RequestId,
    since: Instant,
    asking: Option<(CloudDraftId, Receiver<PatchAnswer>)>,
    warning: Option<String>,
    outcome: Option<Result<SessionId, String>>,
}

#[derive(Default)]
pub(in crate::runtime::bridge) struct Pending(Option<Transfer>);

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
        match job
            .target
            .check(client)
            .and_then(|()| send(client, job.target.command()))
        {
            Ok(request) => {
                self.0 = Some(Transfer {
                    job,
                    request,
                    since: Instant::now(),
                    asking: None,
                    warning: None,
                    outcome: None,
                });
            }
            Err(error) => {
                let _ = job.reply.send(Err(error));
            }
        }
    }
    pub(in crate::runtime::bridge) fn observe(&mut self, feed: &Feed) {
        if let (Some(run), Feed::Event(event)) = (&mut self.0, feed) {
            if run.outcome.is_none() {
                run.observe(&event.kind);
            }
        }
    }

    pub(in crate::runtime::bridge) fn poll(
        &mut self,
        client: &InProcess,
        cache: &mut Vec<EnvironmentData>,
    ) {
        let Some(run) = self.0.as_mut() else { return };
        if let Err(error) = run.answer(client) {
            run.outcome = Some(Err(error));
        }
        if run.since.elapsed() >= TIMEOUT && run.outcome.is_none() {
            run.outcome = Some(Err(
                "No confirmation received. Check the workspace before retrying.".into(),
            ));
        }
        let Some(outcome) = run.outcome.take() else {
            return;
        };
        let result = outcome.and_then(|id| {
            *cache = workspace::snapshot(client)?;
            let session = run.job.target.opened(cache, id)?;
            Ok(Opened {
                session,
                warning: run.warning.take(),
            })
        });
        let _ = run.job.reply.send(result);
        self.0 = None;
    }
}

impl Transfer {
    fn answer(&mut self, client: &InProcess) -> Result<(), String> {
        let Some((draft, receiver)) = &self.asking else {
            return Ok(());
        };
        let answer = match receiver.try_recv() {
            Ok(answer) if self.since.elapsed() < TIMEOUT => answer,
            Err(TryRecvError::Empty) if self.since.elapsed() < TIMEOUT => return Ok(()),
            _ => PatchAnswer::Cancel,
        };
        let confirmation = self.job.target.check(client);
        let answer = if confirmation.is_ok() {
            answer
        } else {
            PatchAnswer::Cancel
        };
        send(
            client,
            CloudCommand::AnswerPatch {
                draft: *draft,
                answer,
            },
        )?;
        self.asking = None;
        confirmation?;
        if answer == PatchAnswer::Cancel {
            return Err("Cloud session cancelled.".into());
        }
        self.since = Instant::now();
        Ok(())
    }

    fn observe(&mut self, kind: &EventKind) {
        let target = &self.job.target;
        let runner = target.runner.id;
        self.outcome = Some(match kind {
            EventKind::CloudPatchOffered { draft } if self.asking.is_none() => {
                let (answer, receiver) = channel();
                self.asking = Some((*draft, receiver));
                let _ = self.job.ask.send(answer);
                return;
            }
            EventKind::EnvironmentChanged {
                environment,
                answers: Some(id),
                changes,
            } if *id == self.request && *environment == target.environment => {
                let Some(session) = changes.iter().find_map(|change| match change {
                    EnvironmentChange::Session { session, .. }
                        if session.group == Some(target.group)
                            && session.cloud.as_ref().is_some_and(|p| p.runner == runner)
                            && target
                                .source
                                .as_ref()
                                .is_none_or(|(id, ..)| session.id == *id) =>
                    {
                        Some(session.id)
                    }
                    _ => None,
                }) else {
                    return;
                };
                Ok(session)
            }
            EventKind::CloudNews(news) => match news {
                CloudNews::PatchProblem { problem } => {
                    self.warning = Some(problem.clone());
                    return;
                }
                CloudNews::AtLimit => {
                    Err("Cloud session limit reached. Close a session first.".into())
                }
                CloudNews::NoRemote => Err("This project has no Git remote to clone.".into()),
                CloudNews::AlreadyCloud | CloudNews::NoSession | CloudNews::NoGroup => {
                    Err(CHANGED.into())
                }
                CloudNews::RunnerFailed { runner: id, reason } if *id == runner => {
                    Err(reason.clone())
                }
                CloudNews::RemoteUnread { error }
                | CloudNews::NotPrepared { error }
                | CloudNews::ResultFailed { error } => Err(error.clone()),
                _ => return,
            },
            _ => return,
        });
    }
}
