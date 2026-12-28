use krad_chat::ChatEvent;

use super::Chat;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::chats) enum TurnStop {
    #[default]
    No,
    Asked,
    Stopped,
}

impl Chat {
    pub(in crate::chats) fn ask_stop(&mut self) {
        if self.working {
            self.stop = TurnStop::Asked;
        }
    }

    pub(in crate::chats) fn settle_stop(&mut self, ended: ChatEvent) -> ChatEvent {
        if self.stop == TurnStop::Asked {
            self.stop = TurnStop::Stopped;
            return ChatEvent::Done;
        }
        self.stop = TurnStop::No;
        ended
    }
}
