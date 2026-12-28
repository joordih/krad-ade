mod closing;
mod diff_comment;
mod extension_tab;
mod file_tab;
mod lead;
mod new_session;
mod panes;
mod session;
mod session_attention;
mod session_changes;
mod session_chat;
mod session_look;
mod session_memory;
mod tab_closing;
mod worker;
mod worker_mode;
mod worker_nest;
pub use closing::*;
pub use diff_comment::*;
pub use extension_tab::*;
pub use file_tab::*;
pub use lead::*;
pub use new_session::*;
pub use panes::*;
pub use session::*;
pub use session_changes::*;
pub use session_look::*;
pub use session_memory::*;
pub use tab_closing::*;
pub use worker::*;
pub use worker_mode::worker_mode;
pub use worker_nest::WorkerNest;

use crate::environment::EnvironmentData;
use crate::ids::{GroupId, TerminalId};
use crate::toolchain::GroupActivation;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TerminalGroup {
    pub id: GroupId,
    pub name: String,
    pub root: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<WorktreeOrigin>,
    #[serde(default, skip_serializing_if = "GroupActivation::is_inherit")]
    pub activation: GroupActivation,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WorktreeOrigin {
    pub repo_root: PathBuf,
    pub branch: String,
}

#[must_use]
pub fn group_name_for(root: &Path) -> String {
    root.file_name().map_or_else(
        || root.to_string_lossy().into_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

impl EnvironmentData {
    pub fn add_group(&mut self, root: PathBuf, worktree: Option<WorktreeOrigin>) -> GroupId {
        let id = self.next_group_id();
        self.insert_group(id, root, worktree);
        id
    }

    #[must_use]
    pub fn next_group_id(&self) -> GroupId {
        GroupId(
            self.groups
                .iter()
                .map(|group| group.id)
                .chain(self.kept_group_ids())
                .map(GroupId::as_u64)
                .max()
                .map_or(1, |last| last + 1),
        )
    }

    pub fn insert_group(
        &mut self,
        id: GroupId,
        root: PathBuf,
        worktree: Option<WorktreeOrigin>,
    ) -> bool {
        if self.group(id).is_some() || self.archived_group_ids().any(|kept| kept == id) {
            return false;
        }
        self.drop_lost_reopens();
        let closed = self.archive.take_project(&root, id);
        self.groups.push(TerminalGroup {
            id,
            name: group_name_for(&root),
            root,
            worktree: worktree.or_else(|| closed?.worktree),
            activation: GroupActivation::Inherit,
        });
        true
    }

    pub fn remove_group(&mut self, id: GroupId) -> Option<TerminalGroup> {
        let index = self.groups.iter().position(|group| group.id == id)?;
        let held: Vec<TerminalId> = self
            .nodes
            .iter()
            .filter(|node| node.group == Some(id))
            .map(|node| node.id)
            .collect();
        for terminal in held {
            self.drop_terminal(terminal);
        }
        let removed = self.groups.remove(index);
        self.sessions.retain(|session| session.group != Some(id));
        self.retired_spend.forget(id);
        self.variant_runs.forget_group(id);
        self.archive.keep_project(&removed);
        self.drop_lost_reopens();
        if self
            .active_session
            .is_some_and(|active| self.session(active).is_none())
        {
            self.active_session = self.heir_session(None);
        }
        self.enter_sessions();
        Some(removed)
    }

    fn kept_group_ids(&self) -> impl Iterator<Item = GroupId> + '_ {
        self.leads()
            .flat_map(|lead| &lead.workers)
            .filter_map(|worker| worker.reopen.as_ref()?.group)
            .chain(self.archived_group_ids())
    }

    fn archived_group_ids(&self) -> impl Iterator<Item = GroupId> + '_ {
        let sessions = self.archive.sessions.iter().map(|session| session.group);
        sessions.chain(self.archive.chats.iter().map(|loose| loose.group))
    }

    #[must_use]
    pub fn group(&self, id: GroupId) -> Option<&TerminalGroup> {
        self.groups.iter().find(|group| group.id == id)
    }

    #[must_use]
    pub fn group_of(&self, terminal: TerminalId) -> Option<&TerminalGroup> {
        let id = self.nodes.iter().find(|node| node.id == terminal)?.group?;
        self.group(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::fixtures::{chat, now, resume, session, Workbench};
    use crate::archive::{Archive, ChatHome, LooseChat};
    use crate::environment::seed_environment;
    use crate::model::ChatChoice;
    use crate::usage::Spend;
    use crate::AgentPreset;

    #[test]
    fn removing_a_group_closes_its_terminals() {
        let mut environment = seed_environment();
        let first = environment.add_group(PathBuf::from("/work/api"), None);
        let second = environment.add_group(PathBuf::from("/work/web"), None);
        assert_ne!(first, second);
        let terminal = environment.nodes[0].id;
        environment.nodes[0].group = Some(first);
        environment.enter_sessions();
        assert_eq!(
            environment
                .group_of(terminal)
                .map(|group| group.name.as_str()),
            Some("api")
        );
        assert!(environment.remove_group(first).is_some());
        assert_eq!(environment.nodes.len(), 2);
        assert!(environment.nodes.iter().all(|node| node.id != terminal));
        assert!(environment.session_of(terminal).is_none());
        assert!(!environment.meta.contains_key(&terminal));
    }

    fn led_from(group: GroupId, held: GroupId) -> SessionLead {
        let mut lead = SessionLead::new(AgentPreset::ClaudeCode, None);
        lead.workers = [(7, group), (8, held)]
            .map(|(terminal, group)| Worker {
                terminal: TerminalId(terminal),
                task: "Fix the refunds".to_owned(),
                session: None,
                reopen: Some(WorkerReopen {
                    harness: AgentPreset::ClaudeCode,
                    group: Some(group),
                    resume: resume("worker"),
                    choice: ChatChoice::default(),
                }),
                reports_to: None,
                led_by: None,
                spent: Spend::default(),
            })
            .into();
        lead
    }

    fn led_bench() -> (EnvironmentData, GroupId) {
        let Workbench { mut data, group } = Workbench::new();
        let worktree = data.add_group(PathBuf::from("/work/fix"), None);
        let lead = led_from(worktree, group);
        let mut archived = session(1, group, now());
        archived.lead = Some(lead.clone());
        data.archive.sessions.push(archived);
        if let Some(session) = data.current_session_mut() {
            session.lead = Some(lead);
        }
        (data, worktree)
    }

    fn reopenable(data: &EnvironmentData) -> Vec<Vec<u64>> {
        data.leads()
            .map(|lead| {
                lead.workers
                    .iter()
                    .filter(|worker| worker.reopen.is_some())
                    .map(|worker| worker.terminal.as_u64())
                    .collect()
            })
            .collect()
    }

    #[test]
    fn removing_a_group_leaves_no_closed_worker_to_reopen_in_the_next_one() {
        let (mut data, worktree) = led_bench();
        assert_eq!(reopenable(&data), [[7, 8], [7, 8]]);
        data.remove_group(worktree);
        assert_eq!(reopenable(&data), [[8], [8]]);
        assert_eq!(data.add_group(PathBuf::from("/work/web"), None), worktree);
        assert_eq!(reopenable(&data), [[8], [8]]);
    }

    #[test]
    fn saved_workers_of_a_missing_group_never_reach_a_new_one() -> serde_json::Result<()> {
        let (mut data, worktree) = led_bench();
        data.groups.retain(|group| group.id != worktree);
        let mut saved: EnvironmentData = serde_json::from_str(&serde_json::to_string(&data)?)?;
        assert_ne!(saved.next_group_id(), worktree);
        let mut reused = saved.clone();
        assert!(reused.insert_group(worktree, PathBuf::from("/work/web"), None));
        assert_eq!(reopenable(&reused), [[8], [8]]);
        saved.restart();
        assert_eq!(reopenable(&saved), [[8], [8]]);
        Ok(())
    }

    #[test]
    fn a_new_group_never_takes_the_id_the_archive_still_names() {
        let loose = |group| LooseChat {
            group,
            home: ChatHome::Gone,
            session_name: "Main".to_owned(),
            closed: now(),
            chat: chat(9, "Review the plan"),
        };
        let keep: [fn(&mut Archive, GroupId, LooseChat); 2] = [
            |archive, group, _| archive.sessions.push(session(1, group, now())),
            |archive, _, loose| archive.chats.push(loose),
        ];
        for keep in keep {
            let Workbench { mut data, group } = Workbench::new();
            keep(&mut data.archive, group, loose(group));
            data.remove_group(group);
            let kept = data.archive.clone();
            assert!(!data.insert_group(group, PathBuf::from("/work/web"), None));
            assert_eq!(data.group(group), None);
            assert_ne!(data.add_group(PathBuf::from("/work/web"), None), group);
            assert_eq!(data.archive, kept);
            data.archive.forget_group(group);
            assert!(data.insert_group(group, PathBuf::from("/work/api"), None));
        }
    }
}
