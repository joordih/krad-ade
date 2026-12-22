use super::super::{Bridge, Request};
use crate::{features::editor::toolchains, ui::Load};
use krad_domain::{Toolchain, ToolchainScope, ToolchainSelection};
use std::{
    path::PathBuf,
    sync::mpsc::{channel, Sender},
};

pub(in crate::runtime::bridge) struct Job {
    dir: PathBuf,
    workspace: String,
    scope: ToolchainScope,
    before: ToolchainSelection,
    choice: Option<Toolchain>,
    reply: Sender<Result<(), String>>,
}

impl Job {
    pub(in crate::runtime::bridge) fn run(self, client: &krad_client::InProcess) {
        let result = crate::runtime::bridge::workspace::snapshot(client).and_then(|envs| {
            if !envs.iter().any(|e| {
                e.name.as_str() == self.workspace
                    && e.host.is_local()
                    && e.groups.iter().any(|g| g.root == self.scope.group_root)
            }) {
                return Err("Project unavailable".to_owned());
            }
            self.persist()
        });
        let _ = self.reply.send(result);
    }

    fn persist(&self) -> Result<(), String> {
        let (mut value, mut choices) = toolchains::preferences(&self.dir)?;
        if choices.selection(&self.scope) != self.before {
            return Err("Selection changed. Rescan before choosing again.".into());
        }
        match (&self.before, &self.choice) {
            (ToolchainSelection::Auto, None) => return Ok(()),
            (ToolchainSelection::Chosen(previous), Some(tool)) if previous.is_same(tool) => {
                return Ok(())
            }
            _ => {}
        }
        match &self.choice {
            Some(tool) if tool.family == self.scope.family => {
                choices.choose(self.scope.clone(), tool.clone());
            }
            Some(_) => return Err("Wrong toolchain family".into()),
            None => choices.forget(&self.scope),
        }
        value["toolchains"] = serde_json::to_value(choices).map_err(|e| e.to_string())?;
        let (errors, reported) = channel();
        let writer = krad_store::LayoutWriter::spawn_reporting(
            krad_store::LayoutFile::View.path_in(&self.dir),
            move |error| {
                let _ = errors.send(error);
            },
        )
        .ok_or("Could not start the view writer")?;
        writer.persist(&value);
        drop(writer);
        reported
            .try_recv()
            .map_or(Ok(()), |e| Err(format!("Cannot save view.json: {e}")))
    }
}

impl Bridge {
    pub(crate) fn save_toolchain(
        &self,
        workspace: String,
        options: &toolchains::Options,
        choice: Option<Toolchain>,
    ) -> Load<()> {
        let (Some(dir), Some(link)) = (&self.profile_dir, &self.link) else {
            return Load::Failed("Profile unavailable".into());
        };
        let (reply, receiver) = channel();
        let job = Job {
            workspace,
            dir: dir.clone(),
            scope: options.scope.clone(),
            before: options.selection.clone(),
            choice,
            reply,
        };
        if self.connected()
            && !self.read_only()
            && link.send.send(Request::Toolchain(Box::new(job))).is_ok()
        {
            Load::Pending(receiver)
        } else {
            Load::Failed("Runtime unavailable".into())
        }
    }
}
