use super::super::{Bridge, Request};
use krad_domain::{Prompt, RewindScope};
use krad_protocol::{AgentRef, ChatCommand};

const UNAVAILABLE: &str = "Runtime unavailable";

impl Bridge {
    pub(crate) fn rewind(
        &mut self,
        key: AgentRef,
        index: usize,
        prompt: Prompt,
        scope: RewindScope,
    ) -> bool {
        let command = ChatCommand::Rewind {
            chat: key.clone(),
            index,
            prompt,
            scope,
        };
        let sent = self.link.as_ref().is_some_and(|link| {
            link.send
                .send(Request::Configure(key.clone(), Box::new(command)))
                .is_ok()
        });
        if sent {
            self.errors.remove(&key);
        } else {
            self.report_chat(key, UNAVAILABLE.into());
        }
        sent
    }

    pub(crate) fn report_chat(&mut self, key: AgentRef, message: String) {
        self.errors.insert(key, message);
    }
}
