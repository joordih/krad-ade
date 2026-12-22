use super::super::{workspace::snapshot, Bridge, Request};
use crate::ui::Load;
use krad_client::InProcess;
use krad_domain::EnvironmentChange;
use krad_domain::{EnvironmentData, NodeEdit, NodeField, SessionEdit, SessionId, TerminalId};
use krad_protocol::{Command, EnvironmentCommand};
use std::sync::mpsc::{channel, Sender};

const STALE: &str = "The workspace changed. Reload the workspace and try again.";

#[derive(Clone, Copy)]
pub(crate) enum Target {
    Workspace,
    Session {
        id: SessionId,
        pane: Option<TerminalId>,
    },
}

pub(in crate::runtime::bridge) struct Job {
    environment: String,
    target: Target,
    original: String,
    title: String,
    reply: Sender<Result<String, String>>,
}

impl Job {
    pub(in crate::runtime::bridge) fn run(
        self,
        client: &InProcess,
        cache: &mut Vec<EnvironmentData>,
    ) {
        let result = self.rename(client, cache);
        let _ = self.reply.send(result);
    }

    fn local<'a>(&self, all: &'a [EnvironmentData]) -> Result<&'a EnvironmentData, String> {
        all.iter()
            .find(|env| {
                env.name.as_str() == self.environment
                    && match self.target {
                        Target::Workspace => true,
                        Target::Session { id, .. } => {
                            env.host.is_local()
                                && env.session(id).is_some_and(|s| s.cloud.is_none())
                        }
                    }
            })
            .ok_or_else(|| STALE.into())
    }

    fn current<'a>(&self, env: &'a EnvironmentData) -> Option<&'a str> {
        let Target::Session { id, pane } = self.target else {
            return Some(env.display_name());
        };
        let session = env.session(id)?;
        if let Some(id) = pane {
            if !session.tiles().any(|tile| tile == id) {
                return None;
            }
            let node = env
                .nodes
                .iter()
                .find(|node| node.id == id && node.cloud.is_none())?;
            Some(&node.title)
        } else {
            Some(&session.name)
        }
    }

    fn rename(
        &self,
        client: &InProcess,
        cache: &mut Vec<EnvironmentData>,
    ) -> Result<String, String> {
        let all = snapshot(client)?;
        let env = self.local(&all)?;
        if self.current(env) != Some(self.original.as_str()) {
            return Err(STALE.into());
        }
        match self.target {
            Target::Workspace => crate::runtime::bridge::workspace::send(
                client,
                Command::Environments(EnvironmentCommand::Change {
                    environment: env.name.clone(),
                    changes: vec![EnvironmentChange::Title {
                        title: Some(self.title.clone()),
                    }],
                }),
            )?,
            Target::Session {
                pane: Some(terminal),
                ..
            } => {
                crate::runtime::mutations::edit(
                    client,
                    env,
                    NodeEdit::Set {
                        terminal,
                        field: NodeField::Title(self.title.clone()),
                    },
                )?;
            }
            Target::Session { id, pane: None } => {
                crate::runtime::mutations::edit(
                    client,
                    env,
                    SessionEdit::Rename {
                        session: id,
                        name: self.title.clone(),
                    },
                )?;
            }
        }
        *cache = snapshot(client)?;
        self.current(self.local(cache)?)
            .filter(|title| *title == self.title)
            .map(str::to_owned)
            .ok_or_else(|| STALE.into())
    }
}

impl Bridge {
    pub(crate) fn rename_title(
        &self,
        environment: &str,
        target: Target,
        original: &str,
        title: &str,
    ) -> Load<String> {
        let title = title.trim();
        if title.is_empty() || title.chars().any(char::is_control) {
            return Load::Failed("Enter a name on one line.".into());
        }
        let (reply, result) = channel();
        let job = Job {
            environment: environment.into(),
            target,
            original: original.into(),
            title: title.into(),
            reply,
        };
        if !self.read_only()
            && self.connected()
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(Request::Rename(job)).is_ok())
        {
            Load::Pending(result)
        } else {
            Load::Failed("Runtime unavailable".into())
        }
    }
}
