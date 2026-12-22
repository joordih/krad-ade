use super::super::{Bridge, Request};
use crate::ui::Load;
use krad_client::InProcess;
use krad_domain::{EnvironmentData, NodeEdit, NodeField, TerminalId, TextScale};
use std::sync::mpsc::{channel, Sender};

pub(in crate::runtime::bridge) struct Job {
    environment: String,
    terminal: TerminalId,
    scale: TextScale,
    reply: Sender<Result<(), String>>,
}

impl Job {
    pub(in crate::runtime::bridge) fn run(self, client: &InProcess, all: &mut [EnvironmentData]) {
        let result = self.apply(client, all);
        let _ = self.reply.send(result);
    }

    fn apply(&self, client: &InProcess, all: &mut [EnvironmentData]) -> Result<(), String> {
        let terminal = self.terminal;
        let env = all
            .iter_mut()
            .find(|env| env.name.as_str() == self.environment && env.host.is_local())
            .ok_or("Workspace unavailable")?;
        let index = env
            .nodes
            .iter()
            .position(|node| node.id == terminal && node.cloud.is_none())
            .ok_or("Tab unavailable")?;
        crate::runtime::mutations::edit(
            client,
            env,
            NodeEdit::Set {
                terminal,
                field: NodeField::TextScale(self.scale),
            },
        )?;
        env.nodes[index].text_scale = self.scale;
        Ok(())
    }
}

impl Bridge {
    pub(crate) fn resize_text(
        &self,
        environment: &str,
        terminal: TerminalId,
        scale: TextScale,
    ) -> Load<()> {
        let (reply, result) = channel();
        let job = Job {
            environment: environment.into(),
            terminal,
            scale,
            reply,
        };
        if self.connected()
            && !self.read_only()
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(Request::Scale(job)).is_ok())
        {
            Load::Pending(result)
        } else {
            Load::Failed("Runtime unavailable".into())
        }
    }
}
