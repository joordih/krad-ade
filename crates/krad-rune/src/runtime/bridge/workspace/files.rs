use super::super::{Bridge, Request};
use crate::{features::drafts::Save, runtime::files as file_commands, ui::Load};
use krad_client::InProcess;
use krad_domain::{EnvironmentData, Host};
use krad_host::HostLink;
use std::{
    path::PathBuf,
    sync::mpsc::{channel, Sender},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Project {
    pub(crate) environment: String,
    pub(crate) host: Host,
    pub(crate) root: PathBuf,
}

pub(in crate::runtime::bridge) struct Open {
    project: Project,
    reply: Sender<Result<HostLink, String>>,
}

impl Open {
    pub(in crate::runtime::bridge) fn run(
        self,
        client: &InProcess,
        environments: &[EnvironmentData],
    ) {
        let project = self.project;
        let result = environments
            .iter()
            .find(|env| env.name.as_str() == project.environment && env.host == project.host)
            .ok_or_else(|| "Workspace changed".to_owned())
            .and_then(|env| file_commands::check_project(client, env, &project.root));
        let _ = self.reply.send(result);
    }
}

impl Bridge {
    pub(crate) fn remote_files(&self, project: Project) -> Load<HostLink> {
        let (reply, receiver) = channel();
        if self.connected()
            && !self.read_only()
            && matches!(project.host, Host::Ssh { .. })
            && self.link.as_ref().is_some_and(|link| {
                link.send
                    .send(Request::ProjectFiles(Box::new(Open { project, reply })))
                    .is_ok()
            })
        {
            Load::Pending(receiver)
        } else {
            Load::Failed("Connect to the workspace to open files.".into())
        }
    }
}

pub(in crate::runtime::bridge) fn save(
    client: &InProcess,
    environments: &[EnvironmentData],
    job: Save,
) {
    let Some(env) = environments
        .iter()
        .find(|env| env.name.as_str() == job.key.environment && env.host == job.key.host)
    else {
        let _ = job.reply.send(Err("Workspace changed".into()));
        return;
    };
    if env.host.is_local() {
        write(client, env, job);
    } else {
        let client = client.clone();
        let env = env.clone();
        let reply = job.reply.clone();
        if let Err(error) = std::thread::Builder::new().spawn(move || write(&client, &env, job)) {
            let _ = reply.send(Err(error.to_string()));
        }
    }
}

fn write(client: &InProcess, env: &EnvironmentData, job: Save) {
    let result = file_commands::save(
        client,
        env,
        &job.key.root,
        &job.key.relative,
        &job.original,
        job.text,
    );
    let _ = job.reply.send(result);
}
