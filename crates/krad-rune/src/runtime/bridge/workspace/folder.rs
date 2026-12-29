use super::super::{Bridge, Request};
use crate::{runtime::profile::Environment, ui::Load};
use krad_client::{InProcess, RuntimeClient};
use krad_domain::{
    new_uuid, EnvironmentData, EnvironmentEdit, EnvironmentName, GroupEdit, Host, WslDistro,
};
use krad_host::{wsl_folder, HostError};
use krad_protocol::{Answer, Command, EnvironmentCommand, HostCommand, Reply, Scope};
use std::{
    path::{Path, PathBuf},
    sync::mpsc::{channel, Sender},
    thread,
    time::Duration,
};

pub(in crate::runtime::bridge) const WAIT: Duration = Duration::from_secs(10);
pub(super) const OFFLINE: &str = "Runtime unavailable";
const FOLDER_THREAD: &str = "rune-remote-folder";
pub(super) const MISSING: &str = "The workspace is unavailable. Reload and try again.";

type FolderReply = Sender<Result<(Environment, PathBuf), String>>;

pub(in crate::runtime::bridge) struct Job {
    pub(super) workspace: Option<String>,
    pub(super) path: PathBuf,
    pub(super) host: Host,
    pub(super) reply: FolderReply,
}

pub(super) fn new_name(open: &[EnvironmentData]) -> Result<EnvironmentName, String> {
    let name = EnvironmentName::new(format!("environment-{}", new_uuid()));
    if open.iter().any(|env| env.name == name) {
        return Err("Could not allocate a workspace. Try again.".into());
    }
    Ok(name)
}

pub(super) fn spawn(
    send: Sender<Request>,
    find: impl FnOnce(FolderReply) -> Result<Job, String> + Send + 'static,
) -> Load<(Environment, PathBuf)> {
    let (reply, result) = channel();
    let started = thread::Builder::new()
        .name(FOLDER_THREAD.to_owned())
        .spawn(move || {
            let problem = match find(reply.clone()) {
                Ok(job) => match send.send(Request::OpenFolder(job)) {
                    Ok(()) => return,
                    Err(_) => OFFLINE.to_owned(),
                },
                Err(problem) => problem,
            };
            if reply.send(Err(problem)).is_err() {
                tracing::debug!("the form closed before its folder was checked");
            }
        });
    match started {
        Ok(_) => Load::Pending(result),
        Err(error) => Load::Failed(error.to_string()),
    }
}

fn local_root(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() || krad_domain::parse_wsl_path(path).is_some() {
        return Err("Enter an absolute local folder path.".into());
    }
    let root = path.canonicalize().map_err(|e| e.to_string())?;
    if !root.is_dir() {
        return Err("Select a folder, not a file.".into());
    }
    Ok(root)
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
        let root = if self.host.is_local() {
            local_root(&self.path)?
        } else {
            self.path.clone()
        };
        let all = snapshot(client)?;
        let (name, command) = if let Some(id) = &self.workspace {
            let env = all
                .iter()
                .find(|e| e.name.as_str() == id && e.host == self.host)
                .ok_or(MISSING)?;
            let holds = |g: &krad_domain::TerminalGroup| {
                g.root == root
                    || (self.host.is_local()
                        && g.root.canonicalize().is_ok_and(|path| path == root))
            };
            if env.groups.iter().any(holds) {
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
            let name = new_name(&all)?;
            let mut env = EnvironmentData::empty(name.clone());
            env.host = self.host.clone();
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
            host: Host::Local,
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
            Load::Failed(OFFLINE.into())
        }
    }
}

impl Bridge {
    pub(crate) fn wsl_distros(&self) -> Load<Vec<WslDistro>> {
        self.ask(Command::Host(HostCommand::WslDistros), |answer| {
            let Answer::WslDistros { distros } = answer else {
                return None;
            };
            Some(distros)
        })
    }

    pub(crate) fn open_wsl_folder(
        &self,
        workspace: Option<String>,
        distro: WslDistro,
        path: String,
    ) -> Load<(Environment, PathBuf)> {
        let Some(send) = self
            .link
            .as_ref()
            .filter(|_| self.connected())
            .map(|link| link.send.clone())
        else {
            return Load::Failed(OFFLINE.into());
        };
        spawn(send, move |reply| {
            Ok(Job {
                workspace,
                path: wsl_folder(&distro, &path).map_err(folder_problem)?,
                host: Host::Wsl { distro },
                reply,
            })
        })
    }
}

pub(super) fn folder_problem(error: HostError) -> String {
    match error {
        HostError::Remote { stderr, .. } if !stderr.is_empty() => stderr,
        other => other.to_string(),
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
