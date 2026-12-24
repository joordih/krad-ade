use agent_client_protocol_schema::v1::CloseSessionRequest;
use std::time::Duration;
use tracing::debug;

use super::Worker;
use crate::live::control::LiveEvent;

const CLOSE_TIMEOUT: Duration = Duration::from_secs(1);

impl<S: FnMut(LiveEvent)> Worker<S> {
    pub(super) fn close_session(&self) {
        if self.gone
            || self.session_open != super::SessionOpen::Open
            || self.connection.is_gone()
            || !self.process.is_alive()
            || !self.capabilities.session_capabilities.close.is_offered()
            || self.launch.runner.in_cloud()
        {
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        if let Err(error) = self
            .connection
            .close_session(&CloseSessionRequest::new(session))
            .wait_timeout(CLOSE_TIMEOUT)
        {
            debug!(%error, "the ACP session did not close before its agent stopped");
        }
    }
}
