use super::super::{Bridge, Request};
use super::folder::{folder_problem, new_name, send, snapshot, spawn, Job, MISSING, OFFLINE};
use crate::{runtime::profile::Environment, ui::Load};
use krad_client::InProcess;
use krad_domain::{EnvironmentData, EnvironmentName, ExtensionMachine, Host};
use krad_host::HostLink;
use krad_protocol::{Command, EnvironmentCommand};
use std::{
    path::{Path, PathBuf},
    sync::mpsc::{channel, Sender},
};

const POSIX_ROOT: char = '/';
const NOT_ABSOLUTE: &str = "Enter an absolute folder path inside the machine.";
const NOT_A_FOLDER: &str = "Enter a folder, not a file.";
const NOT_CONNECTED: &str = "Connect to the workspace to add a project.";

pub(in crate::runtime::bridge) struct Creating {
    machine: ExtensionMachine,
    reply: Sender<Result<Environment, String>>,
}

impl Creating {
    pub(in crate::runtime::bridge) fn run(
        self,
        client: &InProcess,
        cache: &mut Vec<EnvironmentData>,
    ) {
        let created = create(client, cache, self.machine);
        if self.reply.send(created).is_err() {
            tracing::debug!("the window closed before its workspace was created");
        }
    }
}

fn create(
    client: &InProcess,
    cache: &mut Vec<EnvironmentData>,
    machine: ExtensionMachine,
) -> Result<Environment, String> {
    let name = new_name(&snapshot(client)?)?;
    let mut env = EnvironmentData::empty(name.clone());
    env.title = Some(machine.label.clone());
    env.host = Host::Extension { machine };
    send(
        client,
        Command::Environments(EnvironmentCommand::Open {
            environment: Box::new(env),
        }),
    )?;
    *cache = snapshot(client)?;
    let created = cache.iter().find(|env| env.name == name).ok_or(MISSING)?;
    Ok(Environment::from(created.clone()))
}

fn folder_in(link: &HostLink, path: &str) -> Result<PathBuf, String> {
    if !path.starts_with(POSIX_ROOT) {
        return Err(NOT_ABSOLUTE.to_owned());
    }
    let root = link.canonicalize(Path::new(path)).map_err(folder_problem)?;
    if !link.metadata(&root).map_err(folder_problem)?.is_dir() {
        return Err(NOT_A_FOLDER.to_owned());
    }
    Ok(root)
}

impl Bridge {
    pub(crate) fn new_machine_workspace(&self, machine: ExtensionMachine) -> Load<Environment> {
        let (reply, created) = channel();
        let request = Request::NewMachine(Box::new(Creating { machine, reply }));
        let is_sent = self.connected()
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(request).is_ok());
        if is_sent {
            Load::Pending(created)
        } else {
            Load::Failed(OFFLINE.to_owned())
        }
    }

    pub(crate) fn open_machine_folder(
        &self,
        workspace: String,
        host: Host,
        path: String,
    ) -> Load<(Environment, PathBuf)> {
        let environment = EnvironmentName::new(workspace.clone());
        let Some((reaching, send)) = self
            .reach_host(&environment, &host)
            .zip(self.link.as_ref().map(|link| link.send.clone()))
        else {
            return Load::Failed(NOT_CONNECTED.to_owned());
        };
        spawn(send, move |reply| {
            let link = reaching.recv().map_err(|_| OFFLINE.to_owned())??;
            Ok(Job {
                workspace: Some(workspace),
                path: folder_in(&link, &path)?,
                host,
                reply,
            })
        })
    }
}
