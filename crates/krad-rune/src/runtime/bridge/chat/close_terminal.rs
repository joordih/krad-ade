use super::super::{workspace::snapshot, Bridge, Request};
use crate::{features::session::terminal::start::Target, ui::Load};
use krad_client::InProcess;
use krad_domain::{EnvironmentData, NodeEdit};
use krad_protocol::{Command, ErrorCode, Reply, TerminalCommand};
use std::sync::mpsc::{channel, Sender};

const STALE: &str = "The terminal changed. Reload the workspace and try again.";

pub(in crate::runtime::bridge) struct Job {
    target: Target,
    title: String,
    reply: Sender<Result<(), String>>,
}

impl Job {
    pub(in crate::runtime::bridge) fn run(
        &self,
        client: &InProcess,
        cache: &mut Vec<EnvironmentData>,
    ) {
        let _ = self.reply.send(self.close(client, cache));
    }

    fn close(&self, client: &InProcess, cache: &mut Vec<EnvironmentData>) -> Result<(), String> {
        let all = client
            .handle()
            .snapshot(krad_protocol::Scope::Runtime)
            .wait_timeout(crate::runtime::bridge::workspace::WAIT)
            .map_err(|error| error.to_string())?;
        if !self.target.connected(&all) {
            return Err(STALE.into());
        }
        let terminal = self.target.key.terminal;
        let env = all
            .environments
            .iter()
            .find(|env| {
                self.target.valid(env)
                    && env
                        .nodes
                        .iter()
                        .any(|node| node.id == terminal && node.title == self.title)
                    && env.workers_closing_with(terminal).is_empty()
                    && env.worker(terminal).is_none()
            })
            .ok_or(STALE)?;
        let handle = client.handle();
        let command = Command::Terminal(TerminalCommand::Close {
            terminal: self.target.key.clone(),
        });
        match handle
            .send(handle.next_request(), command)
            .wait_timeout(crate::runtime::bridge::workspace::WAIT)
            .map_err(|error| error.to_string())?
        {
            Reply::Accepted
            | Reply::Refused {
                code: ErrorCode::NotFound,
                ..
            } => {}
            Reply::Refused { message, .. } => return Err(message),
        }
        crate::runtime::mutations::edit(client, env, NodeEdit::Close { terminal })?;
        *cache = snapshot(client)?;
        if cache.iter().any(|saved| {
            saved.name == env.name && saved.nodes.iter().all(|node| node.id != terminal)
        }) {
            Ok(())
        } else {
            Err(STALE.into())
        }
    }
}

impl Bridge {
    pub(crate) fn close_shell(&self, target: Target, title: String) -> Load<()> {
        let (reply, result) = channel();
        let job = Box::new(Job {
            target,
            title,
            reply,
        });
        if !self.read_only()
            && self.connected()
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(Request::CloseShell(job)).is_ok())
        {
            Load::Pending(result)
        } else {
            Load::Failed("Runtime unavailable".into())
        }
    }
}
