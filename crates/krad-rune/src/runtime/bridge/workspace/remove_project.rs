use super::super::{
    workspace::{snapshot, WAIT},
    Bridge, Request,
};
use crate::{
    features::chat as chat_view,
    runtime::profile::{Environment, Group},
    ui::Load,
};
use krad_client::InProcess;
use krad_domain::{
    EnvironmentData, EnvironmentName, GroupEdit, GroupId, SessionEdit, SessionId, TerminalId,
};
use krad_protocol::{AgentRef, ChatCommand};
use krad_runtime::{ArchiveAction, ArchiveChange};
use std::{
    path::PathBuf,
    sync::{
        mpsc::{channel, Sender},
        Arc,
    },
};

pub(crate) const STALE: &str = "The project changed. Reload the workspace and try again.";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Project {
    pub(crate) workspace: String,
    pub(crate) group: GroupId,
    pub(crate) root: PathBuf,
    pub(crate) origin: Option<krad_domain::WorktreeOrigin>,
    sessions: Vec<SessionId>,
    panes: Vec<TerminalId>,
    archived: Vec<krad_domain::ArchivedSessionId>,
    loose: Vec<TerminalId>,
}

impl Project {
    pub(crate) fn selected(env: &Environment, group: &Group) -> Option<Self> {
        let id = group.id?;
        if !krad_domain::is_rooted(&group.root)
            || group
                .sessions
                .iter()
                .flat_map(|s| &s.panes)
                .any(|p| p.cloud)
        {
            return None;
        }
        Some(Self {
            workspace: env.id.clone(),
            group: id,
            root: group.root.clone(),
            origin: group.worktree.clone(),
            sessions: group.sessions.iter().map(|s| s.id).collect::<Option<_>>()?,
            panes: group
                .sessions
                .iter()
                .flat_map(|s| &s.panes)
                .map(|p| p.id)
                .collect(),
            archived: env
                .archive
                .sessions
                .iter()
                .filter(|s| s.group == id)
                .map(|s| s.id)
                .collect(),
            loose: env
                .archive
                .chats
                .iter()
                .filter(|c| c.group == id)
                .map(|c| c.chat.terminal)
                .collect(),
        })
    }

    pub(crate) fn has_session(&self, id: SessionId) -> bool {
        self.sessions.contains(&id)
    }

    pub(in crate::runtime::bridge) fn worktree_source(
        &self,
        all: &[EnvironmentData],
    ) -> Result<krad_domain::EnvironmentName, String> {
        let env = all
            .iter()
            .find(|e| e.name.as_str() == self.workspace)
            .ok_or(STALE)?;
        self.validate(env, RemovalKind::Worktree)?;
        let origin = self.origin.as_ref().ok_or(STALE)?;
        if !origin.repo_root.is_absolute()
            || krad_domain::parse_wsl_path(&self.root).is_some()
            || krad_domain::parse_wsl_path(&origin.repo_root).is_some()
            || origin.repo_root.starts_with(&self.root)
        {
            return Err(STALE.into());
        }
        let root = self
            .root
            .canonicalize()
            .map_err(|error| error.to_string())?;
        if all.iter().filter(|e| e.host.is_local()).any(|other| {
            other.groups.iter().any(|g| {
                (other.name != env.name || g.id != self.group)
                    && (g.root.starts_with(&self.root)
                        || (krad_domain::parse_wsl_path(&g.root).is_none()
                            && g.root
                                .canonicalize()
                                .is_ok_and(|path| path.starts_with(&root))))
            })
        }) {
            return Err(
                "Another project uses this worktree. Remove it from that workspace first.".into(),
            );
        }
        let registered = krad_repo::list_worktrees(&krad_host::HostLink::Local, &origin.repo_root)
            .map_err(|error| error.to_string())?;
        if !registered.iter().any(|tree| {
            tree.branch.as_ref() == Some(&origin.branch)
                && (tree.path == self.root
                    || tree.path.canonicalize().is_ok_and(|path| path == root))
        }) {
            return Err(format!(
                "Check out {} in this worktree before removing it.",
                origin.branch
            ));
        }
        Ok(env.name.clone())
    }

    fn validate(&self, env: &EnvironmentData, kind: RemovalKind) -> Result<(), String> {
        let id = self.group;
        let group = env.group(id).ok_or(STALE)?;
        let panes: std::collections::HashSet<_> = self.panes.iter().copied().collect();
        if (kind == RemovalKind::Worktree && !env.host.is_local())
            || group.root != self.root
            || group.worktree != self.origin
            || env.sessions_of(Some(id)).any(|s| s.cloud.is_some())
            || env
                .nodes
                .iter()
                .filter(|n| n.group == Some(id))
                .any(|n| n.cloud.is_some() || !panes.contains(&n.id))
        {
            return Err(STALE.into());
        }
        let sessions: std::collections::HashSet<_> = self.sessions.iter().copied().collect();
        let tiles: std::collections::HashSet<_> = env
            .sessions_of(Some(id))
            .flat_map(krad_domain::Session::tiles)
            .collect();
        if env
            .sessions_of(Some(id))
            .map(|s| s.id)
            .collect::<std::collections::HashSet<_>>()
            != sessions
            || tiles != panes
            || env
                .archive
                .sessions
                .iter()
                .filter(|s| s.group == id)
                .map(|s| s.id)
                .ne(self.archived.iter().copied())
            || env
                .archive
                .chats
                .iter()
                .filter(|c| c.group == id)
                .map(|c| c.chat.terminal)
                .ne(self.loose.iter().copied())
        {
            return Err(STALE.into());
        }
        if kind == RemovalKind::Worktree
            && env.nodes.iter().any(|node| {
                node.group == Some(id)
                    && matches!(
                        node.state,
                        krad_domain::AgentState::Working | krad_domain::AgentState::WaitingForInput
                    )
            })
        {
            return Err("Stop active agents before removing this worktree.".into());
        }
        if env.variant_runs.all().iter().any(|run| {
            (run.group == id
                && (run.holds_worktrees() || run.variants.iter().any(|v| !v.status.is_settled())))
                || run.variants.iter().any(|v| {
                    let orphan = v.status == krad_domain::VariantStatus::Working
                        && self.sessions.is_empty()
                        && self.panes.is_empty();
                    v.worktree
                        .as_ref()
                        .is_some_and(|tree| tree.group == id && tree.path == self.root)
                        && (kind == RemovalKind::Worktree
                            || run.is_picking()
                            || run.recovery.is_some()
                            || !(v.status.is_settled() || orphan))
                })
        }) {
            return Err("Finish the variant run and release its worktrees first.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum RemovalKind {
    #[default]
    Project,
    Close,
    Worktree,
}

pub(in crate::runtime::bridge) struct Job {
    project: Project,
    keeps_history: bool,
    reply: Sender<Result<(), String>>,
}

impl Job {
    pub(in crate::runtime::bridge) fn run(
        &self,
        client: &InProcess,
        cache: &mut Vec<EnvironmentData>,
    ) {
        let _ = self.reply.send(self.remove(client, cache));
    }

    fn remove(&self, client: &InProcess, cache: &mut Vec<EnvironmentData>) -> Result<(), String> {
        let all = snapshot(client)?;
        let env = all
            .iter()
            .find(|e| e.name.as_str() == self.project.workspace)
            .ok_or(STALE)?;
        self.project.validate(env, RemovalKind::Project)?;
        if self.keeps_history {
            return self.close(client, env.name.clone(), cache);
        }
        let group = self.project.group;
        for node in &env.nodes {
            if node.group == Some(group) && node.kind == krad_domain::NodeKind::Chat {
                let chat = AgentRef {
                    environment: env.name.clone(),
                    terminal: node.id,
                };
                crate::runtime::chat::commands::submit(client, ChatCommand::Close { chat })?;
            }
        }
        crate::runtime::mutations::edit(client, env, GroupEdit::Remove { group })?;
        if !self.project.archived.is_empty() || !self.project.loose.is_empty() {
            crate::runtime::mutations::edit(
                client,
                env,
                SessionEdit::ForgetGroupArchive { group },
            )?;
        }
        *cache = snapshot(client)?;
        if cache.iter().any(|e| {
            e.name == env.name
                && e.group(group).is_none()
                && !e.archive.sessions.iter().any(|s| s.group == group)
                && !e.archive.chats.iter().any(|c| c.group == group)
        }) {
            Ok(())
        } else {
            Err(STALE.into())
        }
    }

    fn close(
        &self,
        client: &InProcess,
        environment: EnvironmentName,
        cache: &mut Vec<EnvironmentData>,
    ) -> Result<(), String> {
        let change = ArchiveChange {
            environment,
            group: self.project.group,
            root: self.project.root.clone(),
            archive: Arc::default(),
            action: ArchiveAction::CloseProject,
        };
        client
            .handle()
            .change_archive(Box::new(change))
            .wait_timeout(WAIT)
            .map_err(|error| error.to_string())??;
        *cache = snapshot(client)?;
        Ok(())
    }
}

impl Bridge {
    pub(crate) fn remove_project(
        &self,
        project: Project,
        chat: &chat_view::Model,
        kind: RemovalKind,
    ) -> Load<()> {
        for terminal in &project.panes {
            let key = AgentRef {
                environment: krad_domain::EnvironmentName::new(project.workspace.clone()),
                terminal: *terminal,
            };
            let draft = if self.active.as_ref() == Some(&key) {
                Some(chat)
            } else {
                self.drafts.get(&key)
            };
            if draft.is_some_and(|d| !d.draft_text().is_empty()) || self.attaching(&key) > 0 {
                return Load::Failed("Send or clear unsent chat drafts first.".into());
            }
        }
        let (reply, result) = channel();
        let request = match kind {
            RemovalKind::Project | RemovalKind::Close => Request::RemoveProject(Box::new(Job {
                project,
                keeps_history: kind == RemovalKind::Close,
                reply,
            })),
            RemovalKind::Worktree => Request::Checkout(Box::new(
                crate::runtime::bridge::workspace::worktree::Checkout::Remove { project, reply },
            )),
        };
        if !self.read_only()
            && self.connected()
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(request).is_ok())
        {
            Load::Pending(result)
        } else {
            Load::Failed("Runtime unavailable".into())
        }
    }
}
