use krad_web_listener::{Cancellation, WebAccess};
use std::io;
use std::thread::JoinHandle;

const THREAD: &str = "rune-connect-tailnet";

pub(super) struct Prepared {
    pub(super) cancel: Cancellation,
    pub(super) access: io::Result<WebAccess>,
}

pub(super) struct Preparation {
    cancel: Cancellation,
    thread: Option<JoinHandle<()>>,
}

impl Preparation {
    pub(super) fn start(
        prepare: impl FnOnce(&Cancellation) -> io::Result<WebAccess> + Send + 'static,
        done: impl FnOnce(Prepared) + Send + 'static,
    ) -> io::Result<Self> {
        let cancel = Cancellation::default();
        let signal = cancel.clone();
        let thread = std::thread::Builder::new()
            .name(THREAD.to_owned())
            .spawn(move || {
                let access = prepare(&signal);
                done(Prepared {
                    cancel: signal,
                    access,
                });
            })?;
        Ok(Self {
            cancel,
            thread: Some(thread),
        })
    }
}

impl Drop for Preparation {
    fn drop(&mut self) {
        self.cancel.cancel();
        if let Some(thread) = self.thread.take() {
            if thread.join().is_err() {
                tracing::warn!("asking Tailscale ended with a panic");
            }
        }
    }
}
