use super::Archive;
use crate::group::{TerminalGroup, WorktreeOrigin};
use crate::ids::GroupId;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ArchivedProject {
    pub group: GroupId,
    pub root: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<WorktreeOrigin>,
}

impl Archive {
    fn names(&self, group: GroupId) -> bool {
        self.sessions.iter().any(|session| session.group == group)
            || self.chats.iter().any(|loose| loose.group == group)
    }

    pub(crate) fn keep_project(&mut self, closed: &TerminalGroup) {
        if !self.names(closed.id) {
            return;
        }
        self.projects.push(ArchivedProject {
            group: closed.id,
            root: closed.root.clone(),
            worktree: closed.worktree.clone(),
        });
    }

    pub(crate) fn take_project(&mut self, root: &Path, group: GroupId) -> Option<ArchivedProject> {
        let at = self.projects.iter().rposition(|kept| kept.root == root)?;
        let kept = self.projects.remove(at);
        self.move_group(kept.group, group);
        Some(kept)
    }

    fn move_group(&mut self, from: GroupId, to: GroupId) {
        let sessions = self.sessions.iter_mut();
        let workers = sessions
            .filter_map(|session| {
                if session.group == from {
                    session.group = to;
                }
                session.lead.as_mut()
            })
            .flat_map(|lead| &mut lead.workers);
        for reopen in workers.filter_map(|worker| worker.reopen.as_mut()) {
            if reopen.group == Some(from) {
                reopen.group = Some(to);
            }
        }
        for loose in self.chats.iter_mut().filter(|loose| loose.group == from) {
            loose.group = to;
        }
    }

    pub(super) fn drop_empty_projects(&mut self) {
        let mut projects = std::mem::take(&mut self.projects);
        projects.retain(|kept| self.names(kept.group));
        self.projects = projects;
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::{now, session, Workbench};
    use super::*;
    use crate::agent::AgentPreset;
    use crate::archive::ArchiveRetention;
    use crate::environment::NodeKind;
    use crate::group::{SessionLead, WorkerSpawn};
    use std::time::Duration;

    const ROOT: &str = "/work/api";

    #[test]
    fn a_closed_project_gets_its_history_back_when_its_folder_is_added_again() {
        let mut bench = Workbench::new();
        let chat = bench.push(NodeKind::Chat, Some("chat-1"));
        let session = bench.current();
        assert!(bench.data.archive_session(session, now()).is_some());
        let root = bench.data.groups[0].root.clone();
        let origin = WorktreeOrigin {
            repo_root: PathBuf::from("/work/base"),
            branch: "trial".to_owned(),
        };
        bench.data.groups[0].worktree = Some(origin.clone());
        bench.data.remove_group(bench.group);
        assert_eq!(bench.data.archive.projects.len(), 1);

        let elsewhere = bench.data.add_group(PathBuf::from("/work/other"), None);
        assert_eq!(bench.data.archive.sessions_of(elsewhere).len(), 0);

        let again = bench.data.add_group(root, None);
        assert_ne!(again, bench.group);
        let kept = bench.data.archive.sessions_of(again);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].chats[0].terminal, chat);
        assert_eq!(bench.data.archive.projects, []);
        assert_eq!(
            bench.data.group(again).and_then(|g| g.worktree.clone()),
            Some(origin)
        );
    }

    #[test]
    fn the_agents_of_a_closed_project_reopen_with_their_lead() {
        let mut bench = Workbench::new();
        let lead = bench.push(NodeKind::Chat, Some("lead"));
        let session = bench.current();
        let worker = bench.push(NodeKind::Chat, Some("worker"));
        if let Some(open) = bench.data.session_mut(session) {
            open.lead = Some(SessionLead {
                terminal: Some(lead),
                ..SessionLead::new(AgentPreset::ClaudeCode, None)
            });
        }
        bench.data.open_worker_session(
            worker,
            WorkerSpawn {
                lead: Some(session),
                led_by: None,
                task: "Review".to_owned(),
            },
        );
        let root = bench.data.groups[0].root.clone();
        let kept = bench.data.archive_session(session, now());
        bench.data.remove_group(bench.group);
        let again = bench.data.add_group(root, None);
        let reopened = kept.and_then(|id| bench.data.reopen_with_idle_shells(id, again, now()));
        assert_eq!(reopened.map(|opened| opened.workers.len()), Some(1));
    }

    #[test]
    fn a_project_without_history_is_not_remembered() {
        let mut bench = Workbench::new();
        bench.data.remove_group(bench.group);
        assert_eq!(bench.data.archive.projects, []);
    }

    #[test]
    fn a_closed_project_is_forgotten_with_the_last_of_its_history() {
        let group = GroupId(1);
        let kept = || {
            let mut archive = Archive::default();
            archive.sessions.push(session(1, group, now()));
            archive.projects.push(ArchivedProject {
                group,
                root: PathBuf::from(ROOT),
                worktree: None,
            });
            archive
        };
        let mut forgotten = kept();
        forgotten.forget_group(group);
        let mut cleared = kept();
        cleared.forget_all();
        let mut expired = kept();
        let later = now() + Duration::from_hours(24 * 31);
        expired.expire(ArchiveRetention::ThirtyDays, later);
        for archive in [forgotten, cleared, expired] {
            assert_eq!(archive, Archive::default());
        }
    }
}
