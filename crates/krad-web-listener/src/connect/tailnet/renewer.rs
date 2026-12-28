use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime};

use super::renew_certificate;
use crate::connect::cancellation::Cancellation;

const RENEW_AFTER: Duration = Duration::from_hours(24 * 60);
const RENEW_CHECK_INTERVAL: Duration = Duration::from_hours(12);
const RENEW_THREAD: &str = "krad-tailnet-cert-renew";

fn needs_renewal(cert: &Path, now: SystemTime) -> bool {
    fs::metadata(cert)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| now.duration_since(modified).ok())
        .is_some_and(|age| age >= RENEW_AFTER)
}

pub(in crate::connect) struct CertRenewer {
    cancel: Cancellation,
    thread: Option<JoinHandle<()>>,
}

impl CertRenewer {
    pub(in crate::connect) fn start(root: PathBuf, cert: PathBuf, name: String) -> Option<Self> {
        Self::start_with(
            move || needs_renewal(&cert, SystemTime::now()),
            move |cancel| renew_certificate(&root, &name, cancel),
        )
        .inspect_err(|error| tracing::warn!(%error, "certificate renewal did not start"))
        .ok()
    }

    fn start_with(
        due: impl Fn() -> bool + Send + 'static,
        renew: impl Fn(&Cancellation) -> io::Result<()> + Send + 'static,
    ) -> io::Result<Self> {
        let cancel = Cancellation::default();
        let signal = cancel.clone();
        let thread = thread::Builder::new()
            .name(RENEW_THREAD.to_owned())
            .spawn(move || loop {
                if due() {
                    match renew(&signal) {
                        Err(error) if !signal.is_cancelled() => {
                            tracing::warn!(%error, "could not renew the tailscale certificate");
                        }
                        Ok(()) | Err(_) => {}
                    }
                }
                if signal.wait(RENEW_CHECK_INTERVAL) {
                    return;
                }
            })?;
        Ok(Self {
            cancel,
            thread: Some(thread),
        })
    }
}

impl Drop for CertRenewer {
    fn drop(&mut self) {
        self.cancel.cancel();
        if let Some(thread) = self.thread.take() {
            if thread.join().is_err() {
                tracing::warn!("certificate renewal ended with a panic");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::command::run;
    use super::super::command::tests::{slow_program, PROMPT};
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Instant;

    #[test]
    fn a_renewal_in_progress_does_not_hold_up_its_owner() -> Result<(), Box<dyn std::error::Error>>
    {
        let (renewing, begun) = channel();
        let renewer = CertRenewer::start_with(
            || true,
            move |cancel| {
                renewing.send(()).map_err(io::Error::other)?;
                run(&mut slow_program(), Duration::from_mins(1), cancel).map(drop)
            },
        )?;
        begun.recv_timeout(PROMPT)?;
        let start = Instant::now();
        drop(renewer);
        assert!(start.elapsed() < PROMPT);
        Ok(())
    }

    #[test]
    fn a_certificate_is_renewed_after_two_months() -> io::Result<()> {
        let cert = std::env::temp_dir().join(format!("krad-renew-{}.crt", std::process::id()));
        fs::write(&cert, "certificate")?;
        let modified = fs::metadata(&cert)?.modified()?;
        let days = |days: u64| modified + Duration::from_hours(24 * days);
        assert!(!needs_renewal(&cert, days(59)));
        assert!(needs_renewal(&cert, days(61)));
        fs::remove_file(&cert)
    }
}
