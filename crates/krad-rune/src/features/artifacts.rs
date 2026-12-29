mod card;
mod input;
mod painter;
mod picture;
mod view;

pub(crate) use card::{card, saved, MARK};
pub(crate) use input::compose;
pub(crate) use painter::Painter;
pub(crate) use view::view;

use crate::ui::Load;
use krad_domain::{ArtifactContent, ArtifactId, ArtifactInfo, ArtifactVersion};
use krad_protocol::AgentRef;
use rune::Tx;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Edition {
    pub(crate) artifact: ArtifactId,
    pub(crate) version: ArtifactVersion,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Shown {
    artifact: ArtifactId,
    version: Option<ArtifactVersion>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Step {
    Earlier,
    Later,
}

#[derive(Debug)]
pub(crate) enum News {
    Saved(AgentRef, ArtifactInfo),
    Missed,
}

#[derive(Default)]
pub(crate) struct Model {
    chat: Option<AgentRef>,
    known: Vec<ArtifactInfo>,
    pub(crate) listing: Load<Vec<ArtifactInfo>>,
    shown: Option<Shown>,
    asked: Option<Edition>,
    pub(crate) reading: Load<ArtifactContent>,
    pub(crate) painter: Painter,
}

impl Model {
    pub(crate) fn chat(&self) -> Option<&AgentRef> {
        self.chat.as_ref()
    }

    pub(crate) fn follow(&mut self, chat: Option<&AgentRef>) -> bool {
        if self.chat.as_ref() == chat {
            return false;
        }
        let mut painter = std::mem::take(&mut self.painter);
        painter.clear();
        *self = Self {
            chat: chat.cloned(),
            painter,
            ..Self::default()
        };
        true
    }

    pub(crate) fn hear(&mut self, news: News) -> bool {
        match news {
            News::Saved(chat, info) if self.chat.as_ref() == Some(&chat) => {
                self.learn(info);
                true
            }
            News::Saved(..) => false,
            News::Missed => {
                self.listing = Load::Idle;
                true
            }
        }
    }

    #[cfg(debug_assertions)]
    pub(crate) fn snapshot(&mut self, chat: Option<AgentRef>, known: Vec<ArtifactInfo>) {
        self.chat = chat;
        self.known = known;
    }

    fn learn(&mut self, info: ArtifactInfo) {
        let before = self.edition();
        match self.known.iter_mut().find(|known| known.id == info.id) {
            Some(known) if known.latest <= info.latest => *known = info,
            Some(_) => {}
            None => {
                self.known.push(info);
                self.known.sort_by_key(|known| known.id);
            }
        }
        self.discard_previous(before);
    }

    fn discard_previous(&mut self, before: Option<Edition>) {
        if before != self.edition() {
            self.asked = None;
            self.reading = Load::Idle;
            self.painter.clear();
        }
    }

    pub(crate) fn open(&mut self, artifact: ArtifactId) {
        let before = self.edition();
        self.shown = Some(Shown {
            artifact,
            version: None,
        });
        self.discard_previous(before);
    }

    fn info(&self) -> Option<&ArtifactInfo> {
        match self.shown {
            Some(shown) => self.known.iter().find(|info| info.id == shown.artifact),
            None => self.known.last(),
        }
    }

    pub(crate) fn edition(&self) -> Option<Edition> {
        let info = self.info()?;
        let chosen = self.shown.and_then(|shown| shown.version);
        Some(Edition {
            artifact: info.id,
            version: chosen.unwrap_or(info.latest),
        })
    }

    pub(crate) fn step(&mut self, step: Step) {
        let Some((edition, latest)) = self.edition().zip(self.info().map(|info| info.latest))
        else {
            return;
        };
        let version = match step {
            Step::Earlier => ArtifactVersion(edition.version.0.saturating_sub(1)),
            Step::Later => edition.version.next(),
        };
        if version < ArtifactVersion::FIRST || version > latest {
            return;
        }
        self.shown = Some(Shown {
            artifact: edition.artifact,
            version: (version < latest).then_some(version),
        });
        self.discard_previous(Some(edition));
    }

    pub(crate) fn wanted(&mut self) -> Option<Edition> {
        let edition = self.edition()?;
        if self.asked == Some(edition) {
            return None;
        }
        self.asked = Some(edition);
        Some(edition)
    }

    pub(crate) fn retry(&mut self) {
        self.asked = None;
        self.reading = Load::Idle;
        if matches!(self.listing, Load::Failed(_)) {
            self.listing = Load::Idle;
        }
        self.painter.retry();
    }

    pub(crate) fn poll(&mut self, tx: &mut Tx) -> bool {
        let changed = self.listing.poll(tx) | self.reading.poll(tx);
        if let Load::Ready(listed) = &mut self.listing {
            for info in std::mem::take(listed) {
                self.learn(info);
            }
        }
        if matches!(self.reading, Load::Ready(_)) {
            if let Load::Ready(content) = std::mem::take(&mut self.reading) {
                self.painter.show(content);
            }
        }
        changed
    }

    fn problem(&self) -> Option<&str> {
        match (&self.listing, &self.reading) {
            (Load::Failed(problem), _) if self.known.is_empty() => Some(problem),
            (_, Load::Failed(problem)) => Some(problem),
            _ => self.painter.problem(),
        }
    }
}

#[cfg(test)]
mod tests;
