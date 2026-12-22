use super::super::{Bridge, Request};
use crate::ui::Load;
use krad_client::InProcess;
use krad_domain::{EnvironmentData, GroupActivation, GroupEdit, GroupId};
use std::{
    path::PathBuf,
    sync::mpsc::{channel, Sender},
};

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Project(pub(crate) String, pub(crate) GroupId, pub(crate) PathBuf);

pub(in crate::runtime::bridge) struct Job {
    project: Project,
    change: Option<(GroupActivation, GroupActivation)>,
    reply: Sender<Result<GroupActivation, String>>,
}

impl Job {
    fn current<'a>(
        &self,
        envs: &'a [EnvironmentData],
    ) -> Result<(&'a EnvironmentData, GroupActivation), String> {
        let Project(workspace, id, root) = &self.project;
        let env = envs
            .iter()
            .find(|e| e.name.as_str() == workspace && e.host.is_local())
            .ok_or("Workspace unavailable")?;
        let group = env
            .groups
            .iter()
            .find(|g| g.id == *id && g.root == *root)
            .ok_or("Project unavailable")?;
        Ok((env, group.activation))
    }

    fn apply(
        &self,
        client: &InProcess,
        cache: &mut Vec<EnvironmentData>,
    ) -> Result<GroupActivation, String> {
        let snapshot = crate::runtime::bridge::workspace::snapshot(client)?;
        let (env, mode) = self.current(&snapshot)?;
        let Some((before, activation)) = self.change else {
            return Ok(mode);
        };
        if mode != before {
            return Err("Activation changed. Open the menu again.".into());
        }
        crate::runtime::mutations::edit(
            client,
            env,
            GroupEdit::SetActivation {
                group: self.project.1,
                activation,
            },
        )?;
        *cache = crate::runtime::bridge::workspace::snapshot(client)?;
        let (_, updated) = self.current(cache)?;
        if updated != activation {
            return Err("Could not change activation".into());
        }
        Ok(updated)
    }

    pub(in crate::runtime::bridge) fn run(
        self,
        client: &InProcess,
        cache: &mut Vec<EnvironmentData>,
    ) {
        let _ = self.reply.send(self.apply(client, cache));
    }
}

impl Bridge {
    pub(crate) fn activation(
        &self,
        project: Project,
        change: Option<(GroupActivation, GroupActivation)>,
    ) -> Load<GroupActivation> {
        let (reply, receiver) = channel();
        let job = Job {
            project,
            change,
            reply,
        };
        if self.connected()
            && !self.read_only()
            && self.profile_dir.is_some()
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(Request::Activation(Box::new(job))).is_ok())
        {
            Load::Pending(receiver)
        } else {
            Load::Failed("Runtime unavailable".into())
        }
    }
}
