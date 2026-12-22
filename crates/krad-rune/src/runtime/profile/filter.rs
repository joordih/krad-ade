use super::{Environment, Session};
use std::{cell::RefCell, rc::Rc};

type Positions = Rc<Vec<(usize, usize)>>;

struct Matches {
    query: String,
    positions: Positions,
}

#[derive(Default)]
pub(crate) struct SessionFilter {
    last: RefCell<Option<Matches>>,
}

impl SessionFilter {
    pub(crate) fn invalidate(&mut self) {
        self.last.get_mut().take();
    }

    pub(crate) fn find(&self, env: &Environment, query: &str) -> Positions {
        let mut last = self.last.borrow_mut();
        if let Some(previous) = last.as_ref() {
            if previous.query == query {
                return Rc::clone(&previous.positions);
            }
        }
        let total: usize = env.groups.iter().map(|g| g.sessions.len()).sum();
        let candidates = last.as_ref().filter(|previous| {
            previous.positions.len() <= total / 2 && query.contains(&previous.query)
        });
        let positions = Rc::new(candidates.map_or_else(
            || search(env, query),
            |previous| narrow(env, query, &previous.positions),
        ));
        *last = Some(Matches {
            query: query.to_owned(),
            positions: Rc::clone(&positions),
        });
        positions
    }
}

fn search(env: &Environment, query: &str) -> Vec<(usize, usize)> {
    let mut hits = Vec::new();
    for (g, group) in env.groups.iter().enumerate() {
        let named = group.name.to_lowercase().contains(query);
        for (s, session) in group.sessions.iter().enumerate() {
            if named || matches(session, query) {
                hits.push((g, s));
            }
        }
    }
    hits
}

fn narrow(env: &Environment, query: &str, candidates: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut hits = Vec::new();
    for rows in candidates.chunk_by(|a, b| a.0 == b.0) {
        let Some(group) = env.groups.get(rows[0].0) else {
            continue;
        };
        if group.name.to_lowercase().contains(query) {
            hits.extend_from_slice(rows);
        } else {
            hits.extend(rows.iter().copied().filter(|&(_, index)| {
                group
                    .sessions
                    .get(index)
                    .is_some_and(|session| matches(session, query))
            }));
        }
    }
    hits
}

fn matches(session: &Session, query: &str) -> bool {
    session.title.to_lowercase().contains(query)
        || session.detail.to_lowercase().contains(query)
        || session
            .panes
            .iter()
            .any(|pane| pane.title.to_lowercase().contains(query))
}
