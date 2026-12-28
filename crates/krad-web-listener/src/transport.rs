use krad_runner::Transport;

use crate::listener::start_web_access;

pub fn web_transport() -> Transport {
    Box::new(|root, server| {
        if let Err(error) = start_web_access(root, server) {
            tracing::warn!(%error, "web access did not start");
        }
    })
}
