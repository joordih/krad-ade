use super::Update;
use crate::features::artifacts::News;
use krad_protocol::{EventKind, Feed};

pub(super) fn observe(feed: &Feed, emit: &impl Fn(Update)) {
    let news = match feed {
        Feed::Snapshot(_) => News::Missed,
        Feed::Event(event) => match &event.kind {
            EventKind::ArtifactSaved { chat, artifact } => {
                News::Saved(chat.clone(), artifact.clone())
            }
            _ => return,
        },
    };
    emit(Update::Artifact(news));
}
