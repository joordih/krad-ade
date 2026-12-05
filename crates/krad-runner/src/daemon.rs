use krad_domain::{CloudProcessId, JournalOffset, PairingPermission};
use krad_host::mux::TerminalSize;
use krad_host::runner::wire::{CloudLaunch, Envelope, Reply, Request};
use krad_host::runner::{ensure_private_dir, runner_socket, PROCESS_ENV};

use crate::pairings::authorize;
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::os::unix::fs::OpenOptionsExt as _;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use crate::journal::Journal;
use crate::listing::list_processes;
use crate::piped::start_piped;
use crate::process::{forward_input, stop_group, stream_output, Tracked};
use crate::pty::start_pty;
use crate::restart::adopt_previous;

pub(crate) const PROCESSES_DIR: &str = "processes";
const LOCK_FILE: &str = "daemon.lock";
const DAEMON_RUNNING: &str = "another cloud runner daemon already runs in this root";
const PRIVATE_FILE: u32 = 0o600;
const CONNECTION_THREAD: &str = "krad-cloud-connection";
const NOT_PAIRED: &str = "this installation is not paired with the cloud runner";
const UNKNOWN_PROCESS: &str = "the cloud runner has no process with that id";
const NOT_RUNNING: &str = "that cloud process is not running";
const NO_TERMINAL: &str = "that cloud process has no terminal";
const RESIZE_FAILED: &str = "the cloud process's terminal did not take the new size";

fn marked(mut launch: CloudLaunch, id: &CloudProcessId) -> CloudLaunch {
    launch.env.retain(|(name, _)| name != PROCESS_ENV);
    launch
        .env
        .push((PROCESS_ENV.to_owned(), id.as_str().to_owned()));
    launch
}

pub struct DaemonLock {
    _file: File,
}

impl DaemonLock {
    /// # Errors
    ///
    /// Fails when the root directory cannot be prepared or another daemon holds the lock.
    pub fn acquire(root: &Path) -> io::Result<Self> {
        ensure_private_dir(root)?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(PRIVATE_FILE)
            .open(root.join(LOCK_FILE))?;
        match file.try_lock() {
            Ok(()) => Ok(Self { _file: file }),
            Err(TryLockError::WouldBlock) => {
                Err(io::Error::new(io::ErrorKind::WouldBlock, DAEMON_RUNNING))
            }
            Err(TryLockError::Error(error)) => Err(error),
        }
    }
}

pub struct RunnerDaemon {
    root: PathBuf,
    processes: Mutex<HashMap<CloudProcessId, Arc<Tracked>>>,
}

impl RunnerDaemon {
    #[must_use]
    pub fn new(root: &Path) -> Arc<Self> {
        Arc::new(Self {
            root: root.to_owned(),
            processes: Mutex::new(adopt_previous(&root.join(PROCESSES_DIR))),
        })
    }

    /// # Errors
    pub fn bind(&self) -> io::Result<UnixListener> {
        ensure_private_dir(&self.root)?;
        let socket = runner_socket(&self.root);
        if socket.exists() {
            fs::remove_file(&socket)?;
        }
        UnixListener::bind(socket)
    }

    pub fn serve(self: &Arc<Self>, listener: &UnixListener) {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let daemon = Arc::clone(self);
            let spawned = thread::Builder::new()
                .name(CONNECTION_THREAD.to_owned())
                .spawn(move || {
                    if let Err(error) = daemon.handle(stream) {
                        tracing::debug!(%error, "a cloud runner connection ended");
                    }
                });
            if let Err(error) = spawned {
                tracing::warn!(%error, "could not serve a cloud runner connection");
            }
        }
    }

    fn handle(&self, mut stream: UnixStream) -> io::Result<()> {
        let envelope = match Envelope::read(&mut stream) {
            Ok(envelope) => envelope,
            Err(error) => return Reply::Refused(error.to_string()).write(&mut stream),
        };
        let needed = match envelope.request {
            Request::List => PairingPermission::Read,
            Request::Open { .. } | Request::Stop { .. } | Request::Resize { .. } => {
                PairingPermission::Drive
            }
        };
        let granted = authorize(&self.root, &envelope.pairing);
        if !granted.is_some_and(|granted| granted.allows(needed)) {
            tracing::debug!(install = %envelope.pairing.install, "refused an unpaired client");
            return Reply::Refused(NOT_PAIRED.to_owned()).write(&mut stream);
        }
        match envelope.request {
            Request::Open { id, from, launch } => self.attach(&id, from, launch, stream),
            Request::Stop { id } => self.stop(&id, &mut stream),
            Request::List => Reply::Listed(list_processes(
                &self.root.join(PROCESSES_DIR),
                &self.processes(),
            ))
            .write(&mut stream),
            Request::Resize { id, size } => self.resize(&id, size).write(&mut stream),
        }
    }

    fn attach(
        &self,
        id: &CloudProcessId,
        from: JournalOffset,
        launch: Option<CloudLaunch>,
        mut stream: UnixStream,
    ) -> io::Result<()> {
        let tracked = match self.open(id, launch) {
            Ok(tracked) => tracked,
            Err(reason) => return Reply::Refused(reason.to_owned()).write(&mut stream),
        };
        let end = tracked.written();
        if from > end {
            return Reply::PastEnd { end }.write(&mut stream);
        }
        Reply::Accepted { end }.write(&mut stream)?;
        forward_input(&tracked, stream.try_clone()?);
        stream_output(&tracked, from, &mut stream)
    }

    fn stop(&self, id: &CloudProcessId, stream: &mut UnixStream) -> io::Result<()> {
        let tracked = self.processes().get(id).cloned();
        let Some(tracked) = tracked else {
            return Reply::Refused(UNKNOWN_PROCESS.to_owned()).write(stream);
        };
        let Some(group) = tracked.running_group() else {
            return Reply::Refused(NOT_RUNNING.to_owned()).write(stream);
        };
        Reply::Done.write(stream)?;
        stop_group(group);
        Ok(())
    }

    fn resize(&self, id: &CloudProcessId, size: TerminalSize) -> Reply {
        let tracked = self.processes().get(id).cloned();
        let Some(tracked) = tracked else {
            return Reply::Refused(UNKNOWN_PROCESS.to_owned());
        };
        match tracked.resize(size) {
            None => Reply::Refused(NO_TERMINAL.to_owned()),
            Some(Ok(())) => Reply::Done,
            Some(Err(error)) => {
                tracing::debug!(%error, %id, "a cloud terminal did not resize");
                Reply::Refused(RESIZE_FAILED.to_owned())
            }
        }
    }

    fn processes(&self) -> MutexGuard<'_, HashMap<CloudProcessId, Arc<Tracked>>> {
        self.processes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn open(
        &self,
        id: &CloudProcessId,
        launch: Option<CloudLaunch>,
    ) -> Result<Arc<Tracked>, &'static str> {
        let mut processes = self.processes();
        if let Some(tracked) = processes.get(id) {
            return Ok(Arc::clone(tracked));
        }
        let journal = Journal::new(self.root.join(PROCESSES_DIR).join(id.as_str()));
        let tracked = if journal.exists() {
            Arc::new(Tracked::finished(journal).map_err(|_| UNKNOWN_PROCESS)?)
        } else {
            let launch = marked(launch.ok_or(UNKNOWN_PROCESS)?, id);
            match launch.terminal {
                Some(size) => start_pty(journal, &launch, size)?,
                None => start_piped(journal, &launch)?,
            }
        };
        processes.insert(id.clone(), Arc::clone(&tracked));
        Ok(tracked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_daemon_lock_on_same_root_is_refused() -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!("krad-daemon-lock-{}", std::process::id()));
        let first = DaemonLock::acquire(&root)?;
        let second = DaemonLock::acquire(&root);
        assert!(matches!(
            second,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock
        ));
        drop(first);
        let third = DaemonLock::acquire(&root)?;
        drop(third);
        drop(fs::remove_dir_all(&root));
        Ok(())
    }
}
