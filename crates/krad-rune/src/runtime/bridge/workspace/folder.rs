use super::super::{Bridge, Request};
use crate::{runtime::profile::Environment, ui::Load};
use krad_client::{InProcess, RuntimeClient};
use krad_domain::{new_uuid, EnvironmentData, EnvironmentEdit, EnvironmentName, GroupEdit};
use krad_protocol::{Command, EnvironmentCommand, Reply, Scope};
use std::{
    path::PathBuf,
    sync::mpsc::{channel, Sender},
    time::Duration,
};

pub(in crate::runtime::bridge) const WAIT: Duration = Duration::from_secs(10);
pub(super) const MISSING: &str = "The workspace is unavailable. Reload and try again.";

pub(in crate::runtime::bridge) struct Job {
    workspace: Option<String>,
    path: PathBuf,
    reply: Sender<Result<(Environment, PathBuf), String>>,
}

pub(in crate::runtime::bridge) fn refresh(client: &InProcess, command: krad_protocol::GitCommand) {
    client.post(Command::Git(command));
}

pub(in crate::runtime::bridge) fn snapshot(
    client: &InProcess,
) -> Result<Vec<EnvironmentData>, String> {
    client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(WAIT)
        .map(|s| s.environments)
        .map_err(|error| error.to_string())
}

impl Job {
    pub(in crate::runtime::bridge) fn run(
        self,
        client: &InProcess,
        cache: &mut Vec<EnvironmentData>,
    ) {
        let result = self.open(client, cache);
        let _ = self.reply.send(result);
    }

    fn open(
        &self,
        client: &InProcess,
        cache: &mut Vec<EnvironmentData>,
    ) -> Result<(Environment, PathBuf), String> {
        if !self.path.is_absolute() || krad_domain::parse_wsl_path(&self.path).is_some() {
            return Err("Enter an absolute local folder path.".into());
        }
        let root = self.path.canonicalize().map_err(|e| e.to_string())?;
        if !root.is_dir() {
            return Err("Select a folder, not a file.".into());
        }
        let all = snapshot(client)?;
        let (name, command) = if let Some(id) = &self.workspace {
            let env = all
                .iter()
                .find(|e| e.name.as_str() == id && e.host.is_local())
                .ok_or(MISSING)?;
            if env
                .groups
                .iter()
                .any(|g| g.root == root || g.root.canonicalize().is_ok_and(|path| path == root))
            {
                return Err("This folder is already in the workspace.".into());
            }
            let edit = GroupEdit::Add {
                group: env.next_group_id(),
                root: root.clone(),
                worktree: None,
            };
            (
                env.name.clone(),
                Command::from((env.name.clone(), EnvironmentEdit::from(edit))),
            )
        } else {
            let name = EnvironmentName::new(format!("environment-{}", new_uuid()));
            if all.iter().any(|e| e.name == name) {
                return Err("Could not allocate a workspace. Try again.".into());
            }
            let mut env = EnvironmentData::empty(name.clone());
            let group = env.add_group(root.clone(), None);
            env.title = env.group(group).map(|g| g.name.clone());
            (
                name,
                Command::Environments(EnvironmentCommand::Open {
                    environment: Box::new(env),
                }),
            )
        };
        send(client, command)?;
        *cache = snapshot(client)?;
        let data = cache
            .iter()
            .find(|e| e.name == name && e.groups.iter().any(|g| g.root == root))
            .ok_or(MISSING)?;
        Ok((Environment::from(data.clone()), root))
    }
}

impl Bridge {
    pub(crate) fn refresh_git(&self, workspace: &str, group: krad_domain::GroupId) {
        if self.connected() && !self.read_only() {
            if let Some(link) = &self.link {
                let _ = link
                    .send
                    .send(Request::RefreshGit(krad_protocol::GitCommand {
                        environment: EnvironmentName::new(workspace.to_owned()),
                        group,
                        act: krad_protocol::GitAct::Refresh,
                    }));
            }
        }
    }

    pub(crate) fn open_folder(
        &self,
        workspace: Option<String>,
        path: PathBuf,
    ) -> Load<(Environment, PathBuf)> {
        let (reply, result) = channel();
        let job = Job {
            workspace,
            path,
            reply,
        };
        if self.connected()
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(Request::OpenFolder(job)).is_ok())
        {
            Load::Pending(result)
        } else {
            Load::Failed("Runtime unavailable".into())
        }
    }
}

pub(in crate::runtime::bridge) fn send(client: &InProcess, command: Command) -> Result<(), String> {
    match client
        .handle()
        .send(client.next_request(), command)
        .wait_timeout(WAIT)
        .map_err(|e| e.to_string())?
    {
        Reply::Accepted => Ok(()),
        Reply::Refused { message, .. } => Err(message),
    }
}
