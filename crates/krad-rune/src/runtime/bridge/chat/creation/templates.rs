use super::{Bridge, Created, Job, Load, Request, Task};
use crate::{
    runtime::bridge::workspace::{snapshot, WAIT},
    runtime::chat::commands as chat_commands,
    runtime::mutations as create_chat,
};
use krad_client::{InProcess, RuntimeClient};
use krad_domain::{
    AgentPreset, ChatChoice, EnvironmentData, GroupEdit, TemplateLaunch, TerminalId, WorktreeOrigin,
};
use krad_protocol::{Answer, Command, Reply, RepoAsk, RepoCommand};
use std::{
    path::{Path, PathBuf},
    sync::mpsc::{channel, Sender},
    time::Duration,
};

const UNAVAILABLE: &str = "Runtime unavailable";
const STALE: &str = "Project changed. Reopen the template picker.";
const TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone)]
pub(crate) struct Plan {
    pub(crate) launch: TemplateLaunch,
    pub(crate) harness: AgentPreset,
    pub(crate) choice: ChatChoice,
}

pub(crate) enum Launch {
    Chat(Plan),
    Agent(create_chat::agent::Agent),
}

pub(in crate::runtime::bridge) struct Prepare {
    environment: String,
    root: PathBuf,
    plan: Launch,
    queue: Sender<Request>,
    reply: Sender<Result<Created, String>>,
}

pub(super) struct Prepared {
    plan: Launch,
    tree: Option<(PathBuf, WorktreeOrigin)>,
}

fn source(client: &InProcess, environment: &str, root: &Path) -> Result<EnvironmentData, String> {
    snapshot(client)?
        .into_iter()
        .find(|env| {
            env.host.is_local()
                && env.name.as_str() == environment
                && env.groups.iter().filter(|g| g.root == root).count() == 1
        })
        .ok_or_else(|| STALE.into())
}

impl Prepare {
    pub(in crate::runtime::bridge) fn start(self, client: InProcess) {
        let reply = self.reply.clone();
        let worker = std::thread::Builder::new()
            .name("rune-template".into())
            .spawn(move || {
                let tree = match self.checkout(&client) {
                    Ok(tree) => tree,
                    Err(error) => {
                        let _ = self.reply.send(Err(error));
                        return;
                    }
                };
                let job = Job {
                    host: krad_domain::Host::Local,
                    environment: self.environment,
                    root: self.root,
                    task: Task::Template(Box::new(Prepared {
                        plan: self.plan,
                        tree,
                    })),
                    reply: self.reply.clone(),
                };
                if self.queue.send(Request::Create(Box::new(job))).is_err() {
                    let _ = self.reply.send(Err(UNAVAILABLE.into()));
                }
            });
        if let Err(error) = worker {
            let _ = reply.send(Err(error.to_string()));
        }
    }

    fn checkout(&self, client: &InProcess) -> Result<Option<(PathBuf, WorktreeOrigin)>, String> {
        let branch = match &self.plan {
            Launch::Chat(plan) => {
                create_chat::check_template(client, &self.environment, &self.root, plan.harness)?;
                plan.launch
                    .worktree
                    .as_ref()
                    .map(krad_domain::BranchName::as_str)
            }
            Launch::Agent(agent) => {
                agent.check(client, &self.environment, &self.root)?;
                if let Some(sources) = &agent.docs_sources {
                    let mut path = self.root.clone();
                    for component in Path::new(krad_domain::VAULT_DIR).components() {
                        path.push(component);
                        if path.is_symlink() {
                            return Err("Choose a project with a local notes folder.".into());
                        }
                    }
                    krad_repo::write_docs_sources(&krad_host::HostLink::Local, &self.root, sources)
                        .map_err(|error| error.to_string())?;
                }
                agent.branch.as_deref()
            }
        };
        let Some(branch) = branch else {
            return Ok(None);
        };
        let repo = krad_repo::repo_root(&krad_host::HostLink::Local, &self.root)
            .map_err(|error| error.to_string())?
            .ok_or("A new worktree needs a Git repository.")?;
        let expected = krad_repo::worktree_path(&repo, branch);
        if expected.try_exists().map_err(|e| e.to_string())? {
            return Err(format!("{} already exists.", expected.display()));
        }
        let command = Command::Repo(RepoCommand {
            environment: krad_domain::EnvironmentName::new(self.environment.clone()),
            ask: RepoAsk::AddWorktree {
                repo: repo.clone(),
                name: branch.to_string(),
            },
        });
        let (reply, answer) = client.handle().send_asking(client.next_request(), command);
        if let Reply::Refused { message, .. } =
            reply.wait_timeout(WAIT).map_err(|e| e.to_string())?
        {
            return Err(message);
        }
        match answer.wait_timeout(TIMEOUT) {
            Ok(Answer::WorktreeAdded { worktree })
                if worktree.path == expected && worktree.branch.as_deref() == Some(branch) =>
            {
                Ok(Some((
                    expected,
                    WorktreeOrigin {
                        repo_root: repo,
                        branch: branch.to_string(),
                    },
                )))
            }
            Ok(Answer::Failed { message, .. }) => Err(message),
            _ => Err(format!("Check {} before trying again.", expected.display())),
        }
    }
}

type Started = (EnvironmentData, TerminalId, Option<(String, String)>);

impl Prepared {
    pub(super) fn open(
        &self,
        client: &InProcess,
        environment: &str,
        root: &Path,
    ) -> Result<Started, String> {
        self.create(client, environment, root).map_err(|error| {
            if let Some((path, _)) = &self.tree {
                format!(
                    "{error} The worktree was created at {}. Check it before retrying.",
                    path.display()
                )
            } else {
                error
            }
        })
    }

    fn create(
        &self,
        client: &InProcess,
        environment: &str,
        root: &Path,
    ) -> Result<Started, String> {
        let target = if let Some((path, origin)) = &self.tree {
            let data = source(client, environment, root)?;
            if data.groups.iter().any(|g| g.root == *path) {
                return Err(STALE.into());
            }
            create_chat::edit(
                client,
                &data,
                GroupEdit::Add {
                    group: data.next_group_id(),
                    root: path.clone(),
                    worktree: Some(origin.clone()),
                },
            )?;
            path.as_path()
        } else {
            root
        };
        let plan = match &self.plan {
            Launch::Agent(agent) => {
                let (data, id) = agent.open(client, environment, target)?;
                return Ok((data, id, None));
            }
            Launch::Chat(plan) => plan,
        };
        let launch = &plan.launch;
        let (data, id) = create_chat::named(
            client,
            environment,
            target,
            plan.harness,
            plan.choice.clone(),
            launch.session_name.clone(),
        )?;
        let rejected = chat_commands::start_template(client, &data, id, launch)
            .err()
            .map(|message| (launch.prompt.clone().unwrap_or_default(), message));
        Ok((data, id, rejected))
    }
}

impl Bridge {
    pub(crate) fn launch_template(
        &self,
        environment: String,
        root: PathBuf,
        plan: Launch,
    ) -> Load<Created> {
        let Some(link) = self
            .link
            .as_ref()
            .filter(|_| self.connected() && !self.read_only())
        else {
            return Load::Failed(UNAVAILABLE.into());
        };
        let (reply, receiver) = channel();
        let job = Prepare {
            environment,
            root,
            plan,
            reply,
            queue: link.send.clone(),
        };
        if link.send.send(Request::Prepare(Box::new(job))).is_ok() {
            Load::Pending(receiver)
        } else {
            Load::Failed(UNAVAILABLE.into())
        }
    }
}
