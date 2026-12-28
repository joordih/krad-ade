use super::Model;
use crate::State;
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Seat {
    #[default]
    Main,
    Subagent,
}

impl Seat {
    pub(crate) fn chat(self, s: &State) -> &Model {
        match self {
            Self::Main => &s.home.chat,
            Self::Subagent => s.home.subagent_chat(),
        }
    }

    pub(crate) fn chat_mut(self, s: &mut State) -> &mut Model {
        match self {
            Self::Main => &mut s.home.chat,
            Self::Subagent => s.home.subagent_chat_mut(),
        }
    }

    pub(crate) fn key(self, key: &'static str) -> Cow<'static, str> {
        match self {
            Self::Main => Cow::Borrowed(key),
            Self::Subagent => Cow::Owned(format!("subagent-{key}")),
        }
    }
}
