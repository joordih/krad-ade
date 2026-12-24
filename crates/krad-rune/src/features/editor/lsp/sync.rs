use super::{
    document::{self, Draft, Held, Stamp, Step},
    server::{self, Reply},
    DraftChange, LanguageServers, Life, Slot,
};
use crate::ui::Load;
use krad_host::HostLink;
use krad_lsp::{DocumentChange, LspClient, LspError};
use rune::Tx;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub(super) struct Link<'a> {
    pub(super) client: &'a LspClient,
    pub(super) host: &'a HostLink,
    pub(super) root: &'a Path,
    pub(super) relative: &'a Path,
    pub(super) language: &'a str,
    pub(super) pulls: bool,
    pub(super) reply: Reply,
}

impl Link<'_> {
    fn path(&self) -> PathBuf {
        self.root.join(self.relative)
    }

    fn open(&self, text: String) -> Result<(), LspError> {
        self.client.document(DocumentChange::Opened {
            path: self.path(),
            language: self.language.to_owned(),
            text,
        })?;
        self.pull();
        Ok(())
    }

    fn edit(&self, text: String) -> Result<(), LspError> {
        self.client.document(DocumentChange::Edited {
            path: self.path(),
            text,
        })?;
        self.pull();
        Ok(())
    }

    fn save(&self, text: String) -> Result<(), LspError> {
        let path = self.path();
        self.client.document(DocumentChange::Edited {
            path: path.clone(),
            text,
        })?;
        self.client.document(DocumentChange::Saved { path })?;
        self.pull();
        Ok(())
    }

    fn close(&self) -> Result<(), LspError> {
        self.client
            .document(DocumentChange::Closed { path: self.path() })
    }

    fn pull(&self) {
        if self.pulls {
            server::pull(
                self.client.clone(),
                self.root,
                self.relative,
                self.reply.clone(),
            )
            .unwrap_or_default();
        }
    }
}

fn read_later(host: &HostLink, root: &Path, relative: &Path) -> Load<String> {
    let mut load = Load::Idle;
    let (host, root, relative) = (host.clone(), root.to_path_buf(), relative.to_path_buf());
    load.start(move || document::read(&host, &root, &relative).map_err(|error| error.to_string()));
    load
}

fn open_with(life: &mut Life, link: &Link<'_>, draft: &Draft) -> Result<(), LspError> {
    link.open(draft.text.clone())?;
    *life = Life::Open(Held::Draft(draft.revision));
    Ok(())
}

pub(super) fn advance(
    life: &mut Life,
    link: &Link<'_>,
    draft: Option<&Draft>,
    tx: &mut Tx,
    now: Instant,
) -> Result<Option<Duration>, LspError> {
    match life {
        Life::Closed | Life::Unreadable => match draft {
            Some(draft) => open_with(life, link, draft)?,
            None if matches!(life, Life::Closed) => {
                *life = Life::Reading(read_later(link.host, link.root, link.relative));
            }
            None => {}
        },
        Life::Reading(load) => {
            load.poll(tx);
            match (std::mem::take(load), draft) {
                (Load::Ready(_), Some(draft)) => open_with(life, link, draft)?,
                (Load::Ready(text), None) => {
                    let stamp = Stamp::from(text.as_str());
                    link.open(text)?;
                    *life = Life::Open(Held::Disk(stamp));
                }
                (Load::Failed(_), _) => *life = Life::Unreadable,
                (pending, _) => *load = pending,
            }
        }
        Life::Open(held) => match document::step(*held, draft, now) {
            Step::Idle => {}
            Step::Wait(wait) => return Ok(Some(wait)),
            Step::Share => {
                if let Some(draft) = draft {
                    link.edit(draft.text.clone())?;
                    *held = Held::Draft(draft.revision);
                }
            }
            Step::Revert => {
                *life = Life::Reverting(read_later(link.host, link.root, link.relative));
            }
        },
        Life::Reverting(load) => {
            load.poll(tx);
            match std::mem::take(load) {
                Load::Ready(text) => {
                    let stamp = Stamp::from(text.as_str());
                    link.edit(text)?;
                    *life = Life::Open(Held::Disk(stamp));
                }
                Load::Failed(_) => {
                    link.close()?;
                    *life = Life::Unreadable;
                }
                pending => *load = pending,
            }
        }
    }
    Ok(None)
}

impl LanguageServers {
    pub(super) fn receive_drafts(&mut self, root: &Path, now: Instant) -> bool {
        let mut changed = false;
        while let Ok(change) = self.edits.receive.try_recv() {
            match change {
                DraftChange::Edited {
                    root: project,
                    relative,
                    revision,
                    text,
                } => self.drafts.edit(project, relative, revision, text, now),
                DraftChange::Dropped {
                    root: project,
                    relative,
                } => self.drafts.forget(&project, &relative),
                DraftChange::Saved {
                    root: project,
                    relative,
                    text,
                } => {
                    self.drafts.forget(&project, &relative);
                    if project == root {
                        changed |= self.saved(root, &relative, text);
                    }
                }
            }
        }
        changed
    }

    fn saved(&mut self, root: &Path, relative: &Path, text: String) -> bool {
        let local = HostLink::Local;
        let host = self.setup.as_ref().map_or(&local, |setup| &setup.link);
        let Some(document) = self.documents.get_mut(relative) else {
            return false;
        };
        if matches!(document.life, Life::Reading(_)) {
            document.life = Life::Closed;
            return false;
        }
        if !document.life.shared() {
            return false;
        }
        let Some(target) = &document.target else {
            return false;
        };
        let Some(Slot::Running {
            start,
            server,
            pulls,
            ..
        }) = self.slots.get(&target.plan)
        else {
            return false;
        };
        let link = Link {
            client: &server.client,
            host,
            root,
            relative,
            language: &target.language,
            pulls: *pulls,
            reply: Reply {
                plan: target.plan.clone(),
                start: *start,
                events: self.inbox.send.clone(),
                waker: self.waker.clone(),
            },
        };
        document.life = Life::Open(Held::Disk(Stamp::from(text.as_str())));
        let Err(error) = link.save(text) else {
            return false;
        };
        let plan = target.plan.clone();
        self.settle(
            &plan,
            Slot::Failed(format!("{}: {error}", plan.server.package)),
        )
    }

    pub(super) fn sync_documents(
        &mut self,
        root: &Path,
        tx: &mut Tx,
        now: Instant,
    ) -> (bool, Option<Duration>) {
        let local = HostLink::Local;
        let host = self.setup.as_ref().map_or(&local, |setup| &setup.link);
        let mut failed = Vec::new();
        let mut wait: Option<Duration> = None;
        for (relative, document) in &mut self.documents {
            let Some(target) = &document.target else {
                continue;
            };
            let Some(Slot::Running {
                start,
                server,
                pulls,
                ..
            }) = self.slots.get(&target.plan)
            else {
                continue;
            };
            let link = Link {
                client: &server.client,
                host,
                root,
                relative,
                language: &target.language,
                pulls: *pulls,
                reply: Reply {
                    plan: target.plan.clone(),
                    start: *start,
                    events: self.inbox.send.clone(),
                    waker: self.waker.clone(),
                },
            };
            let draft = self.drafts.latest(root, relative);
            match advance(&mut document.life, &link, draft, tx, now) {
                Ok(Some(next)) => wait = Some(wait.map_or(next, |wait| wait.min(next))),
                Ok(None) => {}
                Err(error) => failed.push((target.plan.clone(), error.to_string())),
            }
        }
        let changed = !failed.is_empty();
        for (plan, reason) in failed {
            self.settle(
                &plan,
                Slot::Failed(format!("{}: {reason}", plan.server.package)),
            );
        }
        (changed, wait)
    }
}
