use super::archive_change::CloseMode;
use crate::runtime::workers::working::agent;
use crate::runtime::Runtime;
use krad_domain::{
    EnvironmentData, EnvironmentEdit, EnvironmentName, GroupId, NodeEdit, NodeKind, Session,
    SessionEdit, SessionId, TerminalId,
};
use std::collections::BTreeMap;

const GONE: &str = "This chat is no longer open.";
const WORKER: &str = "This chat belongs to another agent. Close it from its lead.";
const STARTING: &str = "This chat is still starting. Try again in a moment.";
const TEAM_BUSY: &str = "Its agents are still working. Stop them before closing this chat.";
const CLOUD: &str = "Close the cloud sessions of this project first.";
const NOT_KEPT: &str = "Closed chats are not kept. Turn on the archive in Settings to close them.";

struct Closing {
    session: SessionId,
    chats: Vec<TerminalId>,
    linked: Vec<TerminalId>,
    is_whole: bool,
}

fn plans(data: &EnvironmentData, chats: &[TerminalId]) -> Result<Vec<Closing>, &'static str> {
    let mut sessions: BTreeMap<u64, (SessionId, Vec<TerminalId>)> = BTreeMap::new();
    for &chat in chats {
        let node = data.nodes.iter().find(|node| node.id == chat).ok_or(GONE)?;
        let session = data.session_of(chat).ok_or(GONE)?;
        let is_cloud = node.cloud.is_some()
            || data
                .session(session)
                .is_none_or(|kept| kept.cloud.is_some());
        if node.kind != NodeKind::Chat || is_cloud {
            return Err(GONE);
        }
        if data.worker(chat).is_some() {
            return Err(WORKER);
        }
        let closing = sessions
            .entry(session.as_u64())
            .or_insert_with(|| (session, Vec::new()));
        closing.1.push(chat);
    }
    Ok(sessions
        .into_values()
        .map(|(session, chats)| {
            let is_whole = data
                .session(session)
                .is_some_and(|kept| kept.tiles().all(|tile| chats.contains(&tile)));
            let linked = if is_whole {
                CloseMode::Archive.linked(data, session)
            } else {
                Vec::new()
            };
            Closing {
                session,
                chats,
                linked,
                is_whole,
            }
        })
        .collect())
}

impl Runtime {
    pub(super) fn close_and_keep(
        &mut self,
        name: &EnvironmentName,
        chats: &[TerminalId],
    ) -> Result<(), String> {
        if !self.settings.current.archive_retention.keeps() {
            return Err(NOT_KEPT.into());
        }
        let data = self.environments.data(name).ok_or(GONE)?;
        let plans = plans(data, chats)?;
        if chats.iter().any(|chat| self.is_starting(data, *chat)) {
            return Err(STARTING.into());
        }
        let mut linked = plans.iter().flat_map(|plan| &plan.linked);
        if linked.any(|worker| self.is_busy(name, *worker)) {
            return Err(TEAM_BUSY.into());
        }
        for plan in &plans {
            self.close_plan(name, plan);
        }
        Ok(())
    }

    fn is_starting(&self, data: &EnvironmentData, chat: TerminalId) -> bool {
        let is_saved = data
            .nodes
            .iter()
            .any(|node| node.id == chat && node.archived_chat().is_some());
        let is_empty = self
            .chats
            .tail(&agent(&data.name, chat))
            .is_none_or(<[_]>::is_empty);
        !is_saved && !is_empty
    }

    pub(super) fn close_sessions_of(
        &mut self,
        name: &EnvironmentName,
        group: GroupId,
    ) -> Result<(), String> {
        if !self.settings.current.archive_retention.keeps() {
            return Err(NOT_KEPT.into());
        }
        let data = self.environments.data(name).ok_or(GONE)?;
        let is_worker = |session: &Session| session.tiles().any(|tile| data.worker(tile).is_some());
        let (workers, own): (Vec<&Session>, Vec<&Session>) = data
            .sessions_of(Some(group))
            .partition(|session| is_worker(session));
        let sessions: Vec<SessionId> = own.iter().chain(&workers).map(|open| open.id).collect();
        for session in own.iter().chain(&workers) {
            if session.cloud.is_some() {
                return Err(CLOUD.into());
            }
            if session.tiles().any(|tile| self.is_starting(data, tile)) {
                return Err(STARTING.into());
            }
            let mut linked = CloseMode::Archive.linked(data, session.id).into_iter();
            if linked.any(|worker| {
                data.group_of(worker).is_none_or(|home| home.id != group)
                    && self.is_busy(name, worker)
            }) {
                return Err(TEAM_BUSY.into());
            }
        }
        for session in sessions {
            let Some(data) = self.environments.data(name) else {
                break;
            };
            let Some(chats) = data.session(session).map(|open| open.tiles().collect()) else {
                continue;
            };
            let plan = Closing {
                session,
                linked: CloseMode::Archive.linked(data, session),
                chats,
                is_whole: true,
            };
            self.unlink_workers(name, &plan.chats);
            self.close_plan(name, &plan);
        }
        Ok(())
    }

    fn close_plan(&mut self, name: &EnvironmentName, plan: &Closing) {
        let at = self.clock.wall();
        let mut edits: Vec<EnvironmentEdit> = Vec::new();
        let session = plan.session;
        if plan.is_whole {
            edits.push(SessionEdit::Archive { session, at }.into());
        } else {
            edits.extend(
                plan.chats
                    .iter()
                    .map(|&terminal| NodeEdit::ArchiveChat { terminal, at }.into()),
            );
        }
        self.edit_all(name, &edits);
        for &chat in &plan.chats {
            let chat = agent(name, chat);
            self.chats.stop_turn(&chat, &mut self.outbox);
            self.stop_worker(&chat);
        }
        for &worker in &plan.linked {
            self.close_worker(&agent(name, worker), false);
        }
        let mut edits: Vec<EnvironmentEdit> = plan
            .chats
            .iter()
            .map(|&terminal| NodeEdit::Close { terminal }.into())
            .collect();
        if plan.is_whole {
            edits.push(SessionEdit::Close { session }.into());
        }
        self.edit_all(name, &edits);
    }

    fn edit_all(&mut self, name: &EnvironmentName, edits: &[EnvironmentEdit]) {
        for edit in edits {
            self.environments
                .edit(name.clone(), edit, None, &mut self.outbox);
        }
    }
}
