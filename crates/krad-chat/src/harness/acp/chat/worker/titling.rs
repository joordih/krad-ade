use agent_client_protocol_schema::v1::SetSessionTitleRequest;
use std::thread;
use tracing::debug;

use super::Worker;
use crate::harness::acp::chat::opening::SETUP_TIMEOUT;
use crate::live::control::LiveEvent;

impl<S: FnMut(LiveEvent)> Worker<S> {
    pub(super) fn set_title(&self, title: String, request: u64) {
        let Some(session) = self.session.clone() else {
            return;
        };
        if !self.capabilities.session_capabilities.title.is_offered() {
            return;
        }
        let pending = self
            .connection
            .set_title(&SetSessionTitleRequest::new(session, title));
        let inbound = self.inbound.clone();
        thread::spawn(move || {
            let outcome = pending
                .wait_timeout(SETUP_TIMEOUT)
                .map(|response| response.title)
                .map_err(|error| error.to_string());
            if inbound
                .send(super::super::Inbound::TitleSet { request, outcome })
                .is_err()
            {
                debug!("the ACP chat ended before the agent stored its title");
            }
        });
    }
}
