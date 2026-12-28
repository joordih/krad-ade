use crate::environment::EnvironmentData;
use crate::ids::{GroupId, SessionId};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorkerNest {
    pub leads: HashMap<SessionId, SessionId>,
    pub groups: HashSet<GroupId>,
}

impl EnvironmentData {
    #[must_use]
    pub fn worker_nest(&self) -> WorkerNest {
        let leads: HashMap<SessionId, SessionId> = self
            .sessions
            .iter()
            .filter_map(|session| Some((session.id, session.lead.as_ref()?)))
            .flat_map(|(owner, lead)| {
                let open = lead.workers.iter().filter_map(|worker| worker.session);
                open.filter(move |session| *session != owner)
                    .map(move |session| (session, owner))
            })
            .collect();
        let mut used: HashSet<GroupId> = self
            .leads()
            .flat_map(|lead| &lead.workers)
            .filter_map(|worker| worker.reopen.as_ref()?.group)
            .collect();
        let mut kept = HashSet::new();
        for session in &self.sessions {
            let into = if leads.contains_key(&session.id) {
                &mut used
            } else {
                &mut kept
            };
            into.extend(session.group);
        }
        let groups = self
            .groups
            .iter()
            .filter(|group| group.worktree.is_some())
            .map(|group| group.id)
            .filter(|group| used.contains(group) && !kept.contains(group))
            .collect();
        WorkerNest { leads, groups }
    }
}

#[cfg(test)]
mod tests;
