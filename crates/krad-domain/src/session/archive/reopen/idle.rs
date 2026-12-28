use super::{
    AgentState, ArchivedSession, ArchivedSessionId, ArchivedShell, ChatUsage, EnvironmentData,
    GroupId, NodeKind, Reopened, TerminalId, TerminalNode, TextScale,
};
use crate::{ChatBookmarks, ChatCheckpoints, ChatChoice, TerminalMeta, WorkerSpawn};
use std::time::SystemTime;

impl EnvironmentData {
    pub(crate) fn reopen_with_idle_shells(
        &mut self,
        archived: ArchivedSessionId,
        group: GroupId,
        closed: SystemTime,
    ) -> Option<Reopened> {
        let saved = self
            .archive
            .sessions
            .iter()
            .find(|saved| saved.id == archived)?;
        if saved.group != group
            || saved.closed != closed
            || saved.cloud.is_some()
            || !self.host.is_local()
            || self.next_id == 0
            || self
                .nodes
                .iter()
                .any(|node| node.id.as_u64() >= self.next_id)
            || self
                .sessions
                .iter()
                .any(|session| session.id.as_u64() == u64::MAX)
            || self.group(group).is_none()
        {
            return None;
        }
        let workers = self.worker_targets(saved)?;
        let extra = u64::try_from(workers.len()).ok()?;
        self.next_session_id().as_u64().checked_add(extra)?;
        let mut next = self.next_id;
        if let Some(lead) = &saved.lead {
            for worker in &lead.workers {
                next = next.max(worker.terminal.as_u64().checked_add(1)?);
            }
        }
        let max_chat = saved
            .chats
            .iter()
            .map(|chat| chat.terminal.as_u64())
            .max()
            .unwrap_or_default();
        let count = saved
            .shells
            .len()
            .checked_add(saved.chats.len())?
            .checked_add(saved.files.len())?;
        next.max(max_chat)
            .checked_add(u64::try_from(count).ok()?)?
            .checked_add(extra)?;
        let mut saved = self.archive.take_session(archived)?;
        self.next_id = next;
        let chats = std::mem::take(&mut saved.workers);
        let mut reopened = self.restore_archived(saved)?;
        for (chat, (index, home)) in chats.into_iter().zip(workers) {
            let terminal = self.restore_chat_node(chat, home).terminal;
            let owner = self
                .session_mut(reopened.session)?
                .lead
                .as_mut()?
                .workers
                .get_mut(index)?;
            owner.terminal = terminal;
            let spawn = WorkerSpawn {
                lead: Some(reopened.session),
                led_by: None,
                task: owner.task.clone(),
            };
            self.open_worker_session(terminal, spawn)?;
            self.resume_worker_usage(terminal);
            reopened.workers.push(terminal);
        }
        for shell in reopened.shells.drain(..) {
            self.restore_idle_shell(group, shell);
        }
        if let Some(first) = reopened.chats.first() {
            self.reveal_terminal(first.terminal);
        }
        Some(reopened)
    }

    fn worker_targets(&self, saved: &ArchivedSession) -> Option<Vec<(usize, GroupId)>> {
        let mut targets = Vec::with_capacity(saved.workers.len());
        let Some(lead) = saved.lead.as_ref() else {
            return saved.workers.is_empty().then_some(targets);
        };
        let mut ids = std::collections::HashMap::new();
        for (index, worker) in lead.workers.iter().enumerate() {
            if worker.session.is_some()
                || self.worker(worker.terminal).is_some()
                || ids.insert(worker.terminal, index).is_some()
            {
                return None;
            }
        }
        for chat in &saved.workers {
            let index = ids.remove(&chat.terminal)?;
            let reopen = lead.workers[index].reopen.as_ref()?;
            let group = self.group(reopen.group?)?;
            if reopen.resume != chat.resume
                || reopen.harness != chat.harness
                || !group.root.is_absolute()
                || crate::parse_wsl_path(&group.root).is_some()
            {
                return None;
            }
            targets.push((index, group.id));
        }
        Some(targets)
    }

    fn restore_idle_shell(&mut self, group: GroupId, shell: ArchivedShell) {
        let id = TerminalId(self.next_id);
        self.next_id += 1;
        self.nodes.push(TerminalNode {
            id,
            title: shell.title,
            state: AgentState::Idle,
            harness: None,
            resume: None,
            group: Some(group),
            text_scale: TextScale::default(),
            kind: NodeKind::Terminal,
            file: None,
            extension: None,
            bookmarks: ChatBookmarks::default(),
            usage: ChatUsage::default(),
            checkpoints: ChatCheckpoints::default(),
            choice: ChatChoice::default(),
            cloud: None,
        });
        if let Some(cwd) = shell
            .cwd
            .and_then(|path| path.into_os_string().into_string().ok())
        {
            self.meta.insert(
                id,
                TerminalMeta {
                    cwd,
                    scrollback: Vec::new(),
                },
            );
        }
        self.place_terminal(id, None);
    }
}
