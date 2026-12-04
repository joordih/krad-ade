use krad_domain::Host;
use krad_host::HostLink;
use krad_protocol::{Answer, ErrorCode, FoundMentions};
use krad_repo::{index_files, FileIndex, RepoError};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::jobs::{JobDone, Jobs};
use crate::runtime::AnswerSink;

const FRESH_FOR: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct IndexKey {
    host: Host,
    root: PathBuf,
}

#[derive(Debug)]
struct Indexed {
    index: FileIndex,
    built: Instant,
    stale: bool,
}

impl Indexed {
    fn is_fresh(&self, now: Instant) -> bool {
        !self.stale && now.saturating_duration_since(self.built) < FRESH_FOR
    }
}

#[derive(Debug)]
pub(crate) struct MentionQuery {
    pub(crate) query: String,
    pub(crate) limit: usize,
    pub(crate) sink: AnswerSink,
}

impl MentionQuery {
    fn answer(self, index: &FileIndex) {
        let entries = index
            .search(&self.query, self.limit)
            .into_iter()
            .cloned()
            .collect();
        self.sink
            .deliver(Answer::Mentions(FoundMentions { entries }));
    }
}

#[derive(Debug, Default)]
pub(crate) struct MentionIndexes {
    built: HashMap<IndexKey, Indexed>,
    waiting: HashMap<IndexKey, Vec<MentionQuery>>,
}

#[derive(Debug)]
pub(crate) struct FilesIndexed {
    key: IndexKey,
    index: Result<FileIndex, RepoError>,
}

impl MentionIndexes {
    pub(crate) fn ask(
        &mut self,
        (link, root): (HostLink, PathBuf),
        query: MentionQuery,
        jobs: &Jobs,
    ) {
        let key = IndexKey {
            host: link.host(),
            root,
        };
        if let Some(fresh) = self
            .built
            .get(&key)
            .filter(|indexed| indexed.is_fresh(Instant::now()))
        {
            return query.answer(&fresh.index);
        }
        let waiters = self.waiting.entry(key.clone()).or_default();
        waiters.push(query);
        if waiters.len() > 1 {
            return;
        }
        let job_key = key.clone();
        let started = jobs.run(move || {
            let index = index_files(&link, &job_key.root);
            JobDone::FilesIndexed(FilesIndexed {
                key: job_key,
                index,
            })
        });
        if let Err(error) = started {
            let failed = FilesIndexed {
                key,
                index: Err(RepoError::Io(error)),
            };
            self.indexed(failed, Instant::now());
        }
    }

    pub(crate) fn indexed(&mut self, done: FilesIndexed, now: Instant) {
        let FilesIndexed { key, index } = done;
        let waiters = self.waiting.remove(&key).unwrap_or_default();
        match index {
            Ok(index) => {
                for query in waiters {
                    query.answer(&index);
                }
                let indexed = Indexed {
                    index,
                    built: now,
                    stale: false,
                };
                self.built.insert(key, indexed);
            }
            Err(error) => {
                let message = error.to_string();
                for query in waiters {
                    query.sink.deliver(Answer::Failed {
                        code: ErrorCode::Unavailable,
                        message: message.clone(),
                    });
                }
            }
        }
    }

    pub(crate) fn forget(&mut self) {
        for indexed in self.built.values_mut() {
            indexed.stale = true;
        }
    }

    pub(crate) fn drop_roots(&mut self, host: &Host, roots: &[PathBuf]) {
        self.built
            .retain(|key, _| key.host != *host || !roots.contains(&key.root));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> IndexKey {
        IndexKey {
            host: Host::Local,
            root: PathBuf::from("/work"),
        }
    }

    fn query(sink: AnswerSink) -> MentionQuery {
        MentionQuery {
            query: "main".to_owned(),
            limit: 4,
            sink,
        }
    }

    #[test]
    fn an_index_answers_everyone_waiting_and_stays_fresh_until_it_ages_or_is_forgotten() {
        let mut indexes = MentionIndexes::default();
        let (tx1, mut rx1) = futures::channel::oneshot::channel();
        let (tx2, mut rx2) = futures::channel::oneshot::channel();
        indexes.waiting.insert(
            key(),
            vec![
                query(AnswerSink::new(Some(tx1))),
                query(AnswerSink::new(Some(tx2))),
            ],
        );
        let now = Instant::now();
        let files = FileIndex::new([PathBuf::from("src/main.rs")]);
        indexes.indexed(
            FilesIndexed {
                key: key(),
                index: Ok(files.clone()),
            },
            now,
        );
        for rx in [&mut rx1, &mut rx2] {
            let answer = rx.try_recv().ok().flatten();
            assert!(matches!(
                answer,
                Some(Answer::Mentions(ref found)) if found.entries.len() == 1
            ));
        }
        let kept = &indexes.built[&key()];
        assert!(kept.is_fresh(now));
        assert!(!kept.is_fresh(now + FRESH_FOR));
        indexes.forget();
        assert!(!indexes.built[&key()].is_fresh(now));
        indexes.drop_roots(&Host::Local, &[PathBuf::from("/work")]);
        assert!(indexes.built.is_empty());
    }
}
