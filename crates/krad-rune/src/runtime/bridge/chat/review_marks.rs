use super::super::{Bridge, Request, Update};
use crate::ui::Load;
use krad_client::InProcess;
use krad_domain::{
    EnvironmentChange, EnvironmentData, EnvironmentName, Session, SessionChanges, SessionId,
};
use krad_protocol::{ChangesCommand, Command, EventKind, Feed, Reply};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc::{channel, Sender},
    time::Duration,
};

const WAIT: Duration = Duration::from_secs(10);

pub(in crate::runtime::bridge) struct Job {
    command: ChangesCommand,
    reply: Sender<Result<(), String>>,
}

impl Job {
    pub(in crate::runtime::bridge) fn run(self, client: &InProcess) {
        let handle = client.handle();
        let result = match handle
            .send(handle.next_request(), Command::Changes(self.command))
            .wait_timeout(WAIT)
        {
            Ok(Reply::Accepted) => Ok(()),
            Ok(Reply::Refused { message, .. }) => Err(message),
            Err(error) => Err(error.to_string()),
        };
        let _ = self.reply.send(result);
    }
}

pub(crate) struct Changed {
    pub(crate) environment: String,
    pub(crate) root: PathBuf,
    pub(crate) session: SessionId,
    pub(crate) changes: Option<SessionChanges>,
}

#[derive(Default)]
pub(in crate::runtime::bridge) struct Watch {
    known: HashMap<EnvironmentName, HashMap<SessionId, SessionChanges>>,
}

impl Watch {
    pub(in crate::runtime::bridge) fn initial(cache: &[EnvironmentData]) -> Self {
        let mut watch = Self::default();
        for env in cache.iter().filter(|env| env.host.is_local()) {
            let sessions: HashMap<_, _> = env
                .sessions
                .iter()
                .filter_map(|s| Some((s.id, s.changes.clone()?)))
                .collect();
            if !sessions.is_empty() {
                watch.known.insert(env.name.clone(), sessions);
            }
        }
        watch
    }

    fn update(&mut self, env: &EnvironmentData, new: &Session, emit: &impl Fn(Update)) {
        if new.cloud.is_some() || !env.host.is_local() {
            return;
        }
        let old = self
            .known
            .get(&env.name)
            .and_then(|sessions| sessions.get(&new.id));
        if old == new.changes.as_ref() {
            return;
        }
        let Some(group) = new.group.and_then(|id| env.group(id)) else {
            return;
        };
        if let Some(changes) = &new.changes {
            self.known
                .entry(env.name.clone())
                .or_default()
                .insert(new.id, changes.clone());
        } else if let Some(known) = self.known.get_mut(&env.name) {
            known.remove(&new.id);
        }
        emit(Update::Marks(Changed {
            environment: env.name.as_str().to_owned(),
            root: group.root.clone(),
            session: new.id,
            changes: new.changes.clone(),
        }));
    }

    fn sync(&mut self, env: &EnvironmentData, emit: &impl Fn(Update)) {
        for session in &env.sessions {
            self.update(env, session, emit);
        }
    }

    pub(in crate::runtime::bridge) fn observe(
        &mut self,
        feed: &Feed,
        cache: &[EnvironmentData],
        emit: &impl Fn(Update),
    ) {
        match feed {
            Feed::Snapshot(snapshot) => {
                self.known
                    .retain(|name, _| snapshot.environments.iter().any(|env| &env.name == name));
                for env in &snapshot.environments {
                    self.sync(env, emit);
                }
            }
            Feed::Event(event) => match &event.kind {
                EventKind::EnvironmentOpened { environment } => self.sync(environment, emit),
                EventKind::EnvironmentClosed { environment } => {
                    self.known.remove(environment);
                }
                EventKind::EnvironmentChanged {
                    environment,
                    changes,
                    ..
                } => {
                    let Some(env) = cache.iter().find(|env| &env.name == environment) else {
                        return;
                    };
                    for change in changes {
                        match change {
                            EnvironmentChange::Session { session, .. } => {
                                self.update(env, session, emit);
                            }
                            EnvironmentChange::SessionRemoved { id } => {
                                if let Some(known) = self.known.get_mut(environment) {
                                    known.remove(id);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            },
        }
    }
}

impl Bridge {
    pub(crate) fn set_reviewed(&self, command: ChangesCommand) -> Load<()> {
        let (reply, receiver) = channel();
        if self.connected()
            && !self.read_only()
            && self.link.as_ref().is_some_and(|link| {
                link.send
                    .send(Request::Mark(Box::new(Job { command, reply })))
                    .is_ok()
            })
        {
            Load::Pending(receiver)
        } else {
            Load::Failed("Runtime unavailable".into())
        }
    }
}
