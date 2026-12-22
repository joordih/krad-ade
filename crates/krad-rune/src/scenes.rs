use crate::{Page, State};
#[cfg(debug_assertions)]
mod answer;
pub(crate) mod attention;
pub(crate) mod automations;
pub(crate) mod chrome;
pub(crate) mod editor;
pub(crate) mod kraddie;
pub(crate) mod motion;
pub(crate) mod new_chat;
pub(crate) mod notes;
pub(crate) mod review;
pub(crate) mod session;
pub(crate) mod settings;
#[cfg(debug_assertions)]
pub(crate) mod snapshots;
pub(crate) mod variants;
pub(crate) type Scene = (&'static str, fn(&mut State));
pub(crate) const SCENES: &[Scene] = &[
    ("session", |s| s.open(Page::Session)),
    ("motion", |s| s.open(Page::Motion)),
    ("attention", |s| s.open(Page::Attention)),
    ("review", |s| s.open(Page::Review)),
    ("variants", |s| s.open(Page::Variants)),
    ("kraddie", |s| s.open(Page::Kraddie)),
    ("automations", |s| s.open(Page::Automations)),
    ("editor", |s| s.open(Page::Editor)),
    ("notes", |s| s.open(Page::Notes)),
    ("settings", |s| s.open(Page::Settings)),
    ("new-chat", |s| s.open(Page::NewChat)),
];
