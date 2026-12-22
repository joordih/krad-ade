use super::{Action, Entry};
use crate::{
    runtime::bridge::search::{search_saved, Hit},
    ui::Load,
    State,
};
use krad_domain::{HistoryQuery, Speaker};
use krad_protocol::AgentRef;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const PAUSE: Duration = Duration::from_millis(180);
pub(super) struct Search {
    chat: AgentRef,
    live: bool,
    pub(super) all: bool,
    active: Arc<()>,
    pending: Option<(Instant, HistoryQuery)>,
    hits: Load<Vec<Hit>>,
}

impl Search {
    pub(super) fn reset(&mut self, text: &str) {
        self.active = Arc::default();
        self.pending = HistoryQuery::parse(text).map(|query| (Instant::now() + PAUSE, query));
        self.hits = Load::Idle;
    }

    pub(super) fn entries(&self) -> Vec<Entry> {
        let Load::Ready(hits) = &self.hits else {
            return Vec::new();
        };
        hits.iter()
            .map(|hit| Entry {
                marks: hit.excerpt.marks.clone(),
                group: "In this chat",
                badge: None,
                title: hit.excerpt.text.clone(),
                subtitle: format!(
                    "{} · {}",
                    match hit.speaker {
                        Speaker::User => "You",
                        Speaker::Assistant => "Assistant",
                    },
                    if hit.saved.is_some() {
                        format!("{} from end", usize::MAX - hit.index)
                    } else {
                        (hit.index + 1).to_string()
                    }
                ),
                shortcut: "",
                action: Action::Message(self.chat.clone(), hit.index),
            })
            .collect()
    }

    pub(super) fn status(&self) -> &'static str {
        match self.hits {
            Load::Idle if self.pending.is_none() => {
                "Type at least two characters to find a message"
            }
            Load::Idle | Load::Pending(_) => "Searching this chat…",
            Load::Ready(_) => "No matching messages in this chat",
            Load::Failed(_) => "Could not search this chat",
        }
    }

    fn poll(&mut self, home: &crate::shell::Model, tx: &mut rune::Tx) -> bool {
        if let Some((at, _)) = &self.pending {
            let delay = at.saturating_duration_since(Instant::now());
            if !delay.is_zero() {
                tx.wake_after(delay);
                return false;
            }
        }
        if let Some((_, query)) = self.pending.take() {
            let active = Arc::downgrade(&self.active);
            let all = self.all;
            if home.bridge.searchable(&self.chat) {
                self.hits = home.bridge.search_messages(&self.chat, query, active, all);
            } else if let Some(page) = home.detail.saved_page().cloned() {
                self.hits
                    .start(move || search_saved(page, &query, &active, all));
            }
            tx.wake_after(Duration::ZERO);
            return true;
        }
        self.hits.poll(tx)
    }
}

impl super::Model {
    pub(crate) fn track_chat(&mut self, chat: AgentRef, live: bool, all: bool) {
        self.chat = Some(Search {
            chat,
            live,
            all,
            active: Arc::default(),
            pending: None,
            hits: Load::Idle,
        });
    }

    pub(crate) fn poll_chat(&mut self, home: &crate::shell::Model, tx: &mut rune::Tx) -> bool {
        let Some(search) = self.chat.as_mut() else {
            return false;
        };
        if home.search_chat().as_ref() != Some(&search.chat)
            || home.bridge.searchable(&search.chat) != search.live
        {
            if search.all {
                self.cancel(tx);
            } else {
                self.chat = None;
            }
            return true;
        }
        search.poll(home, tx)
    }
}

pub(crate) fn show(s: &mut State, chat: &AgentRef, index: usize, tx: &mut rune::Tx) {
    let saved = s
        .palette
        .chat
        .as_ref()
        .and_then(|search| match &search.hits {
            Load::Ready(hits) if &search.chat == chat => {
                hits.iter().find(|hit| hit.index == index)?.saved.clone()
            }
            _ => None,
        });
    s.palette.cancel(tx);
    let home = &mut s.home;
    if home.search_chat().as_ref() != Some(chat) {
        return;
    }
    if let Some(batch) = saved {
        if !home.bridge.searchable(chat) {
            home.chat.show_saved(index, batch.start, batch.messages, tx);
        }
    } else {
        home.bridge.show_hit(chat, index, &mut home.chat, tx);
    }
}
