use krad_web_listener::{Cancellation, WebAccess};
use std::io;
use std::thread::JoinHandle;

const THREAD: &str = "rune-connect-tailnet";

pub(super) struct Prepared {
    pub(super) request: Cancellation,
    pub(super) access: io::Result<WebAccess>,
}

pub(super) struct Preparation {
    pub(super) request: Cancellation,
    thread: Option<JoinHandle<()>>,
}

impl Preparation {
    pub(super) fn start(
        request: Cancellation,
        prepare: impl FnOnce(&Cancellation) -> io::Result<WebAccess> + Send + 'static,
        done: impl FnOnce(Prepared) + Send + 'static,
    ) -> io::Result<Self> {
        let signal = request.clone();
        let thread = std::thread::Builder::new()
            .name(THREAD.to_owned())
            .spawn(move || {
                let access = prepare(&signal);
                done(Prepared {
                    request: signal,
                    access,
                });
            })?;
        Ok(Self {
            request,
            thread: Some(thread),
        })
    }

    pub(super) fn finish(mut self) {
        self.join();
    }

    fn join(&mut self) {
        if let Some(thread) = self.thread.take() {
            if thread.join().is_err() {
                tracing::warn!("asking Tailscale ended with a panic");
            }
        }
    }
}

impl Drop for Preparation {
    fn drop(&mut self) {
        if self.thread.is_some() {
            self.request.cancel();
            self.join();
        }
    }
}
