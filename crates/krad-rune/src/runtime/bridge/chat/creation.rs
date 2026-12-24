pub(in crate::runtime::bridge) mod templates;
use super::super::{Bridge, Request};
use crate::{
    features::chat::start::Fork, runtime::chat::commands as chat_commands,
    runtime::mutations as create_chat, ui::Load,
};
use krad_domain::{AgentPreset, EnvironmentData, SessionId, TerminalId};
use krad_protocol::AgentRef;
use std::{
    path::PathBuf,
    sync::mpsc::{channel, Sender},
};

pub(crate) struct Created {
    pub(crate) data: Box<EnvironmentData>,
    pub(crate) id: TerminalId,
    pub(crate) session: Option<SessionId>,
    pub(crate) rejected: Option<(String, String)>,
}

enum Task {
    Template(Box<templates::Prepared>),
    Reopen(create_chat::archive::Selection),
    FirstTerminal,
    Terminal(SessionId, Option<TerminalId>),
    Wsl(SessionId, TerminalId),
    Fork {
        session: SessionId,
        harness: AgentPreset,
        choice: krad_domain::ChatChoice,
        fork: Fork,
    },
    Chat {
        session: Option<SessionId>,
        harness: AgentPreset,
        choice: krad_domain::ChatChoice,
        text: Option<String>,
        resume: Option<krad_domain::ResumeId>,
    },
}

pub(in crate::runtime::bridge) struct Job {
    host: krad_domain::Host,
    environment: String,
    root: PathBuf,
    task: Task,
    reply: Sender<Result<Created, String>>,
}

type Forked = (EnvironmentData, TerminalId, Option<(String, String)>);

fn open_fork(
    client: &krad_client::InProcess,
    destination: create_chat::Destination<'_>,
    root: &std::path::Path,
    (session, harness, choice): (SessionId, AgentPreset, krad_domain::ChatChoice),
    fork: &Fork,
) -> Result<Forked, String> {
    let (data, id) = create_chat::add(client, destination, root, session, harness, choice)?;
    let started = match fork {
        Fork::Whole(from) => chat_commands::fork(client, &data, id, from),
        Fork::Quoted(text) => {
            chat_commands::send(client, &data, id, text, chat_commands::Conversation::New)
        }
    };
    let rejected = started.err().map(|message| (String::new(), message));
    Ok((data, id, rejected))
}

impl Job {
    pub(in crate::runtime::bridge) fn run(
        self,
        client: &krad_client::InProcess,
        environments: &mut [EnvironmentData],
    ) {
        let result = self.create(client, environments);
        let _ = self.reply.send(result);
    }
    fn create(
        &self,
        client: &krad_client::InProcess,
        environments: &mut [EnvironmentData],
    ) -> Result<Created, String> {
        let target = environments
            .iter_mut()
            .find(|env| env.name.as_str() == self.environment)
            .ok_or("Workspace unavailable")?;
        if target.host != self.host {
            return Err("Workspace destination changed.".into());
        }
        let destination = create_chat::Destination {
            environment: &self.environment,
            host: &self.host,
        };
        let (data, id, session, rejected) = match &self.task {
            Task::Template(plan) => {
                let (data, id, rejected) = plan.open(client, &self.environment, &self.root)?;
                (data, id, None, rejected)
            }
            Task::Reopen(selection) => {
                let (data, id) = selection.reopen(client, &self.environment, &self.root)?;
                (data, id, None, None)
            }
            Task::Wsl(session, anchor) => {
                let (data, id) = create_chat::add_wsl(
                    client,
                    &self.environment,
                    &self.root,
                    *session,
                    *anchor,
                    krad_runtime::TerminalLaunch::local_wsl()
                        .ok_or("WSL launcher unavailable on this computer.")?,
                )?;
                (data, id, Some(*session), None)
            }
            Task::FirstTerminal => {
                let (data, id) = create_chat::create_terminal(client, destination, &self.root)?;
                (data, id, None, None)
            }
            Task::Terminal(session, anchor) => {
                let (data, id) =
                    create_chat::add_terminal(client, destination, &self.root, *session, *anchor)?;
                (data, id, Some(*session), None)
            }
            Task::Fork {
                session,
                harness,
                choice,
                fork,
            } => {
                let chat = (*session, *harness, choice.clone());
                let (data, id, rejected) = open_fork(client, destination, &self.root, chat, fork)?;
                (data, id, Some(*session), rejected)
            }
            Task::Chat {
                session,
                harness,
                choice,
                text,
                resume,
            } => {
                let (data, id) = match session {
                    Some(session) => create_chat::add(
                        client,
                        destination,
                        &self.root,
                        *session,
                        *harness,
                        choice.clone(),
                    )?,
                    None => match resume {
                        Some(resume) => create_chat::create_resumed(
                            client,
                            destination,
                            &self.root,
                            *harness,
                            choice.clone(),
                            resume.clone(),
                        )?,
                        None => create_chat::create(
                            client,
                            destination,
                            &self.root,
                            *harness,
                            choice.clone(),
                        )?,
                    },
                };
                let rejected = text.as_ref().and_then(|text| {
                    chat_commands::send(client, &data, id, text, chat_commands::Conversation::New)
                        .err()
                        .map(|message| (text.clone(), message))
                });
                (data, id, *session, rejected)
            }
        };
        target.clone_from(&data);
        Ok(Created {
            data: Box::new(data),
            id,
            session,
            rejected,
        })
    }
}

impl Bridge {
    pub(crate) fn create(
        &self,
        environment: String,
        root: PathBuf,
        harness: AgentPreset,
        choice: krad_domain::ChatChoice,
        text: Option<String>,
    ) -> Load<Created> {
        self.request(
            environment,
            root,
            Task::Chat {
                session: None,
                harness,
                choice,
                text,
                resume: None,
            },
        )
    }

    pub(crate) fn create_resumed(
        &self,
        environment: String,
        root: PathBuf,
        harness: AgentPreset,
        choice: krad_domain::ChatChoice,
        resume: krad_domain::ResumeId,
    ) -> Load<Created> {
        self.request(
            environment,
            root,
            Task::Chat {
                session: None,
                harness,
                choice,
                text: None,
                resume: Some(resume),
            },
        )
    }

    pub(crate) fn current_model(
        &self,
        key: &AgentRef,
    ) -> Option<(AgentPreset, Option<krad_domain::ModelId>)> {
        if self.active.as_ref() != Some(key) {
            return None;
        }
        let summary = self
            .summary
            .as_ref()
            .filter(|summary| summary.tail.chat == *key)?;
        let chat = &summary.state;
        Some((chat.harness, chat.chosen_model.clone()))
    }
    pub(crate) fn add_chat(
        &self,
        environment: String,
        root: PathBuf,
        session: SessionId,
        harness: AgentPreset,
        choice: krad_domain::ChatChoice,
        text: Option<String>,
    ) -> Load<Created> {
        if self.read_only() {
            return Load::Failed("Runtime unavailable".into());
        }
        self.request(
            environment,
            root,
            Task::Chat {
                session: Some(session),
                harness,
                choice,
                text,
                resume: None,
            },
        )
    }

    pub(crate) fn fork_chat(
        &self,
        environment: String,
        root: PathBuf,
        session: SessionId,
        (harness, choice): (AgentPreset, krad_domain::ChatChoice),
        fork: Fork,
    ) -> Load<Created> {
        self.request(
            environment,
            root,
            Task::Fork {
                session,
                harness,
                choice,
                fork,
            },
        )
    }

    pub(crate) fn reopen(
        &self,
        environment: String,
        root: PathBuf,
        selection: create_chat::archive::Selection,
    ) -> Load<Created> {
        self.request(environment, root, Task::Reopen(selection))
    }

    pub(crate) fn add_wsl(
        &self,
        environment: String,
        root: PathBuf,
        session: SessionId,
        anchor: TerminalId,
    ) -> Load<Created> {
        self.request(environment, root, Task::Wsl(session, anchor))
    }

    pub(crate) fn create_terminal(&self, environment: String, root: PathBuf) -> Load<Created> {
        self.request(environment, root, Task::FirstTerminal)
    }

    pub(crate) fn add_terminal(
        &self,
        environment: String,
        root: PathBuf,
        session: SessionId,
        anchor: Option<TerminalId>,
    ) -> Load<Created> {
        self.request(environment, root, Task::Terminal(session, anchor))
    }

    fn request(&self, environment: String, root: PathBuf, task: Task) -> Load<Created> {
        if self.read_only() {
            return Load::Failed("Runtime unavailable".into());
        }
        let (reply, receiver) = channel();
        let job = Job {
            host: self.workspace_host(&environment).clone(),
            environment,
            root,
            task,
            reply,
        };
        if self.connected
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(Request::Create(Box::new(job))).is_ok())
        {
            Load::Pending(receiver)
        } else {
            Load::Failed("Runtime unavailable".into())
        }
    }

    pub(crate) fn recover(&mut self, key: AgentRef, text: String, message: String) {
        self.drafts
            .entry(key.clone())
            .or_default()
            .restore_draft(text);
        self.errors.insert(key, message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{ChatChoice, EnvironmentName, ModelId, PermissionMode};

    #[test]
    fn new_tab_uses_the_selected_provider_model_and_permissions(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir();
        let name = "local";
        let mut env = EnvironmentData::empty(EnvironmentName::new(name.into()));
        env.add_group(root.clone(), None);
        let mut setup = krad_runtime::RuntimeSetup::default();
        setup.environments.state.environments.push(env);
        let client = krad_client::InProcess::new(krad_runtime::Runtime::start(setup)?);
        let choice = ChatChoice {
            model: ModelId::parse("saved"),
            mode: Some(PermissionMode::Auto),
            ..Default::default()
        };
        let (data, source) =
            create_chat::create(&client, name, &root, AgentPreset::ClaudeCode, choice)?;
        let session = data.session_of(source).ok_or("no session")?;
        let model = ModelId::parse("current").ok_or("missing id")?;
        let job = |provider| Job {
            host: krad_domain::Host::Local,
            environment: name.into(),
            root: root.clone(),
            task: Task::Chat {
                session: Some(session),
                harness: provider,
                choice: ChatChoice {
                    model: Some(model.clone()),
                    mode: Some(PermissionMode::Manual),
                    ..Default::default()
                },
                text: None,
                resume: None,
            },
            reply: channel().0,
        };
        let mut environments = [data];
        let created = job(AgentPreset::Codex).create(&client, &mut environments)?;
        assert_eq!(created.data.nodes.len(), 2);
        let node = created
            .data
            .nodes
            .iter()
            .find(|node| node.id == created.id)
            .ok_or("missing chat")?;
        assert_eq!(node.harness, Some(AgentPreset::Codex));
        assert_eq!(node.choice.model, Some(model));
        assert_eq!(node.choice.mode, Some(PermissionMode::Manual));
        Ok(())
    }
}
