use super::{edit, fresh_ids, local_root, local_tiles, project, CHANGED, NOT_LOCAL};
use krad_client::InProcess;
use krad_domain::{
    Archive, ArchivedSession, ArchivedSessionId, EnvironmentData, EnvironmentEdit, GroupId,
    NodeEdit, SessionEdit, TerminalId,
};
use krad_protocol::Scope;
use std::{path::Path, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Session(ArchivedSessionId),
    Chat(TerminalId),
}

pub(crate) struct Selection {
    pub(crate) source: Arc<Archive>,
    pub(crate) group: GroupId,
    pub(crate) target: Target,
}

pub(crate) fn unsupported(session: &ArchivedSession) -> Option<&'static str> {
    if session.cloud.is_some() {
        Some("Cloud session")
    } else if session
        .files
        .iter()
        .any(|file|matches!(&file.view,krad_domain::FileView::Commit(id) if id.0.parse::<krad_domain::GitObjectId>().is_err()))
    {
        Some("Invalid commit ID")
    } else if session.chat_count() == 0 && session.files.is_empty() && session.shells.is_empty() {
        Some("Empty session")
    } else {
        None
    }
}

impl Selection {
    fn preview(&self, data: &mut EnvironmentData) -> Result<(EnvironmentEdit, TerminalId), String> {
        let group = self.group;
        match self.target {
            Target::Session(id) => {
                let saved = self
                    .source
                    .sessions
                    .iter()
                    .find(|s| s.id == id && s.group == group)
                    .ok_or(CHANGED)?;
                let root = &data.group(group).ok_or(CHANGED)?.root;
                if unsupported(saved).is_some()
                    || saved
                        .files
                        .iter()
                        .any(|file| crate::runtime::profile::project_file(root, file).is_none())
                    || data.archive.sessions.iter().find(|s| s.id == id) != Some(saved)
                {
                    return Err(CHANGED.into());
                }
                let command = SessionEdit::ReopenWithIdleShells {
                    archived: id,
                    group,
                    closed: saved.closed,
                }
                .into();
                let krad_domain::Edited::Reopened(opened) = data.edit(&command) else {
                    return Err(CHANGED.into());
                };
                let first = opened
                    .chats
                    .first()
                    .map(|chat| chat.terminal)
                    .or_else(|| data.session(opened.session)?.tiles().next())
                    .or_else(|| opened.workers.first().copied())
                    .ok_or(CHANGED)?;
                Ok((command, first))
            }
            Target::Chat(terminal) => {
                let saved = self
                    .source
                    .chats
                    .iter()
                    .find(|c| c.chat.terminal == terminal && c.group == group)
                    .ok_or(CHANGED)?;
                if data
                    .archive
                    .chats
                    .iter()
                    .find(|chat| chat.chat.terminal == terminal)
                    != Some(saved)
                {
                    return Err(CHANGED.into());
                }
                let opened = data.reopen_archived_chat(terminal).ok_or(CHANGED)?;
                Ok((
                    NodeEdit::ReopenArchivedChat { terminal }.into(),
                    opened.terminal,
                ))
            }
        }
    }

    pub(crate) fn reopen(
        &self,
        client: &InProcess,
        environment: &str,
        root: &Path,
    ) -> Result<(EnvironmentData, TerminalId), String> {
        local_root(environment, root)?;
        if krad_domain::parse_wsl_path(root).is_some() {
            return Err(NOT_LOCAL.into());
        }
        let snapshot = || {
            client
                .handle()
                .snapshot(Scope::Runtime)
                .wait_timeout(super::TIMEOUT)
                .map_err(|error| error.to_string())
        };
        let state = snapshot()?;
        let mut data = state
            .environments
            .into_iter()
            .find(|e| e.name.as_str() == environment && e.host.is_local())
            .ok_or(CHANGED)?;
        if project(&data, root)? != self.group || !fresh_ids(&data) {
            return Err(CHANGED.into());
        }
        let (command, id) = self.preview(&mut data)?;
        let session = data.active_session.ok_or(CHANGED)?;
        let workers = data.open_workers(session);
        if data.session_of(id) != Some(session) && !workers.contains(&id) {
            return Err(CHANGED.into());
        }
        let tiles = local_tiles(&data, session, self.group)?;
        let expected = data
            .nodes
            .iter()
            .find(|node| node.id == id)
            .ok_or(CHANGED)?;
        edit(client, &data, command)?;
        let current = snapshot()?
            .environments
            .into_iter()
            .find(|e| e.name == data.name && e.host.is_local())
            .ok_or(CHANGED)?;
        if current.active_session != Some(session)
            || current.open_workers(session) != workers
            || workers.iter().any(|&worker| {
                data.worker(worker) != current.worker(worker)
                    || data.session_of(worker) != current.session_of(worker)
                    || data.nodes.iter().find(|node| node.id == worker)
                        != current.nodes.iter().find(|node| node.id == worker)
            })
            || local_tiles(&current, session, self.group)? != tiles
            || !current.nodes.iter().any(|node| {
                node.id == id
                    && node.resume == expected.resume
                    && node.harness == expected.harness
                    && node.file == expected.file
            })
        {
            return Err(CHANGED.into());
        }
        Ok((current, id))
    }
}
