use super::super::{
    workspace::{send, snapshot},
    Bridge, Request,
};
use crate::{features::chat as chat_view, runtime::profile::Environment, ui::Load};
use krad_client::InProcess;
use krad_domain::{
    AgentState, ArchivedSessionId, EnvironmentData, EnvironmentName, GroupId, SessionId,
    TerminalId, DEFAULT_ENVIRONMENT,
};
use krad_protocol::{Command, EnvironmentCommand};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc::{channel, Sender},
};

pub(crate) const STALE: &str = "The workspace changed. Reload it and try again.";

#[derive(Eq, PartialEq)]
pub(crate) struct Target {
    pub(crate) id: String,
    pub(crate) name: String,
    groups: Vec<(GroupId, PathBuf)>,
    sessions: HashMap<SessionId, (Option<GroupId>, Vec<TerminalId>)>,
    archive: Vec<ArchivedSessionId>,
    loose: Vec<TerminalId>,
}

impl Target {
    pub(crate) fn selected(env: &Environment) -> Option<Self> {
        let mut sessions = HashMap::new();
        for group in &env.groups {
            for s in &group.sessions {
                if s.panes.iter().any(|pane| pane.cloud) {
                    return None;
                }
                sessions.insert(
                    s.id?,
                    (group.id, s.panes.iter().map(|pane| pane.id).collect()),
                );
            }
        }
        Some(Self {
            id: env.id.clone(),
            name: env.name.clone(),
            groups: env
                .groups
                .iter()
                .filter_map(|g| Some((g.id?, g.root.clone())))
                .collect(),
            sessions,
            archive: env.archive.sessions.iter().map(|s| s.id).collect(),
            loose: env.archive.chats.iter().map(|c| c.chat.terminal).collect(),
        })
    }

    pub(crate) fn scope(&self) -> String {
        let projects = self.groups.len();
        let sessions = self.sessions.len();
        format!(
            "{} · {}",
            if projects == 1 {
                "1 project".to_owned()
            } else {
                format!("{projects} projects")
            },
            if sessions == 1 {
                "1 session".to_owned()
            } else {
                format!("{sessions} sessions")
            }
        )
    }

    fn validate(&self, env: &EnvironmentData) -> Result<(), String> {
        if env.display_name() != self.name
            || env
                .groups
                .iter()
                .map(|g| (g.id, &g.root))
                .ne(self.groups.iter().map(|(id, root)| (*id, root)))
            || env.sessions.len() != self.sessions.len()
            || env.sessions.iter().any(|s| {
                s.cloud.is_some()
                    || !self.sessions.get(&s.id).is_some_and(|(group, panes)| {
                        *group == s.group && s.tiles().eq(panes.iter().copied())
                    })
            })
            || env
                .archive
                .sessions
                .iter()
                .map(|s| s.id)
                .ne(self.archive.iter().copied())
            || env
                .archive
                .chats
                .iter()
                .map(|c| c.chat.terminal)
                .ne(self.loose.iter().copied())
        {
            return Err(STALE.into());
        }
        if env.nodes.iter().any(|node| {
            node.cloud.is_some()
                || matches!(
                    node.state,
                    AgentState::Working | AgentState::WaitingForInput
                )
        }) {
            return Err("Stop active agents and move cloud sessions home first.".into());
        }
        if env
            .variant_runs
            .all()
            .iter()
            .any(|run| run.holds_worktrees() || run.variants.iter().any(|v| !v.status.is_settled()))
        {
            return Err("Finish variant runs and release their worktrees first.".into());
        }
        Ok(())
    }
}

pub(in crate::runtime::bridge) struct Job {
    target: Target,
    reply: Sender<Result<Option<Environment>, String>>,
}

impl Job {
    pub(in crate::runtime::bridge) fn run(
        &self,
        client: &InProcess,
        cache: &mut Vec<EnvironmentData>,
    ) {
        let _ = self.reply.send(self.close(client, cache));
    }

    fn close(
        &self,
        client: &InProcess,
        cache: &mut Vec<EnvironmentData>,
    ) -> Result<Option<Environment>, String> {
        let all = snapshot(client)?;
        let env = all
            .iter()
            .find(|env| env.name.as_str() == self.target.id)
            .ok_or(STALE)?;
        self.target.validate(env)?;
        send(
            client,
            Command::Environments(EnvironmentCommand::Close {
                environment: env.name.clone(),
            }),
        )?;
        *cache = snapshot(client)?;
        if cache.iter().any(|other| other.name == env.name) {
            return Err(STALE.into());
        }
        if !cache.is_empty() {
            return Ok(None);
        }
        let empty = EnvironmentData::empty(EnvironmentName::new(DEFAULT_ENVIRONMENT.to_owned()));
        send(
            client,
            Command::Environments(EnvironmentCommand::Open {
                environment: Box::new(empty),
            }),
        )?;
        *cache = snapshot(client)?;
        cache
            .iter()
            .find(|e| e.name.as_str() == DEFAULT_ENVIRONMENT)
            .cloned()
            .map(Environment::from)
            .map(Some)
            .ok_or_else(|| STALE.into())
    }
}

impl Bridge {
    pub(crate) fn close_workspace(
        &self,
        target: Target,
        current: &chat_view::Model,
    ) -> Load<Option<Environment>> {
        let owns = |key: &krad_protocol::AgentRef| key.environment.as_str() == target.id;
        if (self
            .active
            .as_ref()
            .or(self.saved_chat.as_ref())
            .is_some_and(owns)
            && !current.draft_text().is_empty())
            || self
                .drafts
                .iter()
                .any(|(key, draft)| owns(key) && !draft.draft_text().is_empty())
            || self
                .attached
                .keys()
                .any(|key| owns(key) && self.attaching(key) > 0)
        {
            return Load::Failed("Send or clear unsent chat drafts first.".into());
        }
        let (reply, result) = channel();
        let job = Box::new(Job { target, reply });
        if !self.read_only()
            && self.connected()
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(Request::CloseWorkspace(job)).is_ok())
        {
            Load::Pending(result)
        } else {
            Load::Failed("Runtime unavailable".into())
        }
    }

    pub(crate) fn forget_workspace(&mut self, id: &str, current: &mut chat_view::Model) {
        let keep = |key: &krad_protocol::AgentRef| key.environment.as_str() != id;
        self.drafts.retain(|key, _| keep(key));
        self.attached.retain(|key, _| keep(key));
        self.answering.retain(|key, _| keep(key));
        self.errors.retain(|key, _| keep(key));
        if self
            .active
            .as_ref()
            .or(self.saved_chat.as_ref())
            .is_some_and(|key| !keep(key))
        {
            *current = chat_view::Model::default();
            self.active = None;
            self.saved_chat = None;
            self.summary = None;
            self.reading.clear();
            self.problem = None;
            self.composer.show(None);
            if let Some(link) = &self.link {
                let _ = link.send.send(Request::Select(None));
            }
        }
    }
}
