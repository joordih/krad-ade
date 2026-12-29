use super::Place;
use crate::runtime::profile::Environment;
use krad_domain::{SessionId, WorkerNest};
use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

pub(super) struct Nesting {
    groups: HashSet<usize>,
    moved: HashSet<Place>,
    workers: HashMap<Place, Vec<Place>>,
}

impl Nesting {
    pub(super) fn new(env: &Environment, nest: &WorkerNest) -> Self {
        let involved: HashSet<SessionId> =
            nest.leads.iter().flat_map(|(at, by)| [*at, *by]).collect();
        let mut places: HashMap<SessionId, Place> = HashMap::new();
        for (at, group) in env.groups.iter().enumerate() {
            for (index, session) in group.sessions.iter().enumerate() {
                if let Some(id) = session.id.filter(|id| involved.contains(id)) {
                    places.insert(id, (at, index));
                }
            }
        }
        let is_moved = |worker: SessionId| {
            let mut at = worker;
            for _ in 0..nest.leads.len() {
                let Some(lead) = nest.leads.get(&at) else {
                    return false;
                };
                let (Some(home), Some(over)) = (places.get(&at), places.get(lead)) else {
                    return false;
                };
                if home.0 != over.0 {
                    return true;
                }
                at = *lead;
            }
            false
        };
        let mut groups = HashSet::new();
        let mut moved = HashSet::new();
        let mut workers: HashMap<Place, Vec<Place>> = HashMap::new();
        for (worker, lead) in &nest.leads {
            if !is_moved(*worker) {
                continue;
            }
            if let (Some(home), Some(over)) = (places.get(worker), places.get(lead)) {
                groups.extend([home.0, over.0]);
                moved.insert(*home);
                workers.entry(*over).or_default().push(*home);
            }
        }
        for own in workers.values_mut() {
            own.sort_unstable();
        }
        Self {
            groups,
            moved,
            workers,
        }
    }

    pub(super) fn placed(&self, group: usize, count: usize) -> Option<Rc<[Place]>> {
        if !self.groups.contains(&group) {
            return None;
        }
        let mut rows = Vec::new();
        let own = (0..count).map(|index| (group, index));
        for place in own.filter(|place| !self.moved.contains(place)) {
            let mut next = vec![place];
            while let Some(place) = next.pop() {
                rows.push(place);
                next.extend(self.workers.get(&place).into_iter().flatten().rev());
            }
        }
        Some(rows.into())
    }
}
