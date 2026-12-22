use super::super::{Bridge, Request};
use crate::{features::chat::PAGE_SIZE, runtime::chat::feed::SharedChat, ui::Load};
use krad_domain::{snippet, tokens, ChatMessage, HistoryQuery, Speaker};
use krad_protocol::{AgentRef, Answer, ChatCommand, Command, Reply};
use std::sync::{
    mpsc::{channel, Sender},
    Arc, Weak,
};

const LIMIT: usize = 12;
const UNAVAILABLE: &str = "Chat history is unavailable";

#[derive(Clone)]
pub(crate) struct SavedBatch {
    pub(crate) start: usize,
    pub(crate) messages: Arc<[Arc<ChatMessage>]>,
}

pub(crate) struct Hit {
    pub(crate) saved: Option<SavedBatch>,
    pub(crate) index: usize,
    pub(crate) speaker: Speaker,
    pub(crate) excerpt: krad_domain::Snippet,
}

struct Search {
    summary: Arc<SharedChat>,
    query: HistoryQuery,
    active: Weak<()>,
    hits: Vec<Hit>,
}

pub(in crate::runtime::bridge) struct Job {
    search: Search,
    reply: Sender<Result<Vec<Hit>, String>>,
}

impl Job {
    pub(in crate::runtime::bridge) fn start(self, client: &krad_client::InProcess) {
        if self.search.active.upgrade().is_none() {
            return;
        }
        let handle = client.handle().clone();
        let _ = std::thread::Builder::new().spawn(move || {
            let _ = self.reply.send(self.search.run(Some(&handle)));
        });
    }
}

impl Search {
    fn scan(&mut self, index: usize, message: &ChatMessage) -> bool {
        if self.active.upgrade().is_none() {
            return false;
        }
        if matches(&self.query, &message.text) {
            self.hits.push(Hit {
                index,
                saved: None,
                speaker: message.speaker,
                excerpt: snippet(&message.text, &self.query),
            });
        }
        self.hits.len() < LIMIT
    }

    fn run(mut self, handle: Option<&krad_runtime::RuntimeHandle>) -> Result<Vec<Hit>, String> {
        let summary = Arc::clone(&self.summary);
        let tail = &summary.tail;
        for i in (0..tail.messages.len()).rev() {
            if !self.scan(tail.from + i, &tail.messages[i]) {
                return Ok(self.hits);
            }
        }
        let Some(handle) = handle else {
            return Ok(self.hits);
        };
        let mut end = tail.from;
        while end > 0 && self.active.upgrade().is_some() {
            let command = Command::Chat(ChatCommand::Page {
                chat: tail.chat.clone(),
                before: end,
                count: PAGE_SIZE,
            });
            let (reply, answer) = handle.send_asking(handle.next_request(), command);
            if !matches!(
                reply.wait_timeout(crate::runtime::bridge::workspace::WAIT),
                Ok(Reply::Accepted)
            ) {
                return Err(UNAVAILABLE.into());
            }
            let page = match answer.wait_timeout(crate::runtime::bridge::workspace::WAIT) {
                Ok(Answer::ChatPage(page))
                    if page.chat == tail.chat
                        && page.from < end
                        && page.from.checked_add(page.messages.len()) == Some(end) =>
                {
                    page
                }
                Ok(Answer::Failed { message, .. }) => return Err(message),
                _ => return Err(UNAVAILABLE.into()),
            };
            for (i, message) in page.messages.iter().enumerate().rev() {
                if !self.scan(page.from + i, message) {
                    return Ok(self.hits);
                }
            }
            end = page.from;
        }
        Ok(self.hits)
    }
}

pub(crate) fn search_saved(
    mut page: crate::runtime::profile::TranscriptPage,
    query: &HistoryQuery,
    active: &Weak<()>,
    all: bool,
) -> Result<Vec<Hit>, String> {
    let mut hits = Vec::new();
    let mut start = usize::MAX;
    loop {
        start = start.checked_sub(page.messages.len()).ok_or(UNAVAILABLE)?;
        for (i, message) in page.messages.iter().enumerate().rev() {
            if active.strong_count() == 0 {
                return Ok(Vec::new());
            }
            if matches(query, &message.text) {
                hits.push(Hit {
                    index: start + i,
                    speaker: message.speaker,
                    excerpt: snippet(&message.text, query),
                    saved: Some(SavedBatch {
                        start,
                        messages: Arc::clone(&page.messages),
                    }),
                });
                if hits.len() == LIMIT {
                    return Ok(hits);
                }
            }
        }
        if !all || active.strong_count() == 0 {
            break;
        }
        let Some(previous) = page.previous_batch()? else {
            break;
        };
        page = previous;
    }
    Ok(hits)
}

fn matches(query: &HistoryQuery, text: &str) -> bool {
    let mut remaining: Vec<_> = query.terms.iter().enumerate().collect();
    for token in tokens(text) {
        remaining.retain(|(index, term)| {
            if query.open_ended && *index + 1 == query.terms.len() {
                !token.term.starts_with(term.as_str())
            } else {
                token.term != **term
            }
        });
        if remaining.is_empty() {
            return true;
        }
    }
    false
}

impl Bridge {
    pub(crate) fn searchable(&self, chat: &AgentRef) -> bool {
        self.connected
            && self.active.as_ref() == Some(chat)
            && self
                .summary
                .as_ref()
                .is_some_and(|s| s.tail.chat == *chat && s.tail.len > 0)
    }

    pub(crate) fn search_messages(
        &self,
        chat: &AgentRef,
        query: HistoryQuery,
        active: Weak<()>,
        all: bool,
    ) -> Load<Vec<Hit>> {
        let Some(summary) = self.summary.as_ref().filter(|_| self.searchable(chat)) else {
            return Load::Failed(UNAVAILABLE.into());
        };
        let search = Search {
            summary: Arc::clone(summary),
            query,
            active,
            hits: Vec::new(),
        };
        if !all || summary.tail.from == 0 {
            let mut result = Load::Idle;
            result.start(move || search.run(None));
            return result;
        }
        let (reply, rx) = channel();
        if self.link.as_ref().is_some_and(|link| {
            link.send
                .send(Request::Search(Box::new(Job { search, reply })))
                .is_ok()
        }) {
            Load::Pending(rx)
        } else {
            Load::Failed(UNAVAILABLE.into())
        }
    }

    pub(crate) fn show_hit(
        &self,
        chat: &AgentRef,
        index: usize,
        model: &mut crate::features::chat::Model,
        tx: &mut rune::Tx,
    ) {
        if let Some(summary) = self.summary.as_ref().filter(|_| self.searchable(chat)) {
            model.show_message(index, summary.tail.from, summary.tail.len, tx);
        }
    }
}
