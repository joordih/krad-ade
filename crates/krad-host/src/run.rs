use std::io::{ErrorKind, Read, Write};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender};
use std::thread;
use std::time::{Duration, Instant};

use crate::error::{HostError, Waited};

const STDERR_LIMIT_BYTES: usize = 16 * 1024;
const READER_THREAD: &str = "krad-ade-host-output";
const CHUNK_BYTES: usize = 8 * 1024;
const QUEUED_CHUNKS: usize = 16;
const EXIT_POLL: Duration = Duration::from_millis(50);
const PIPE_GRACE: Duration = Duration::from_secs(1);

enum Chunk {
    Out(Vec<u8>),
    Err(Vec<u8>),
}

struct Limits {
    stderr_bytes: usize,
    deadline: Option<(Instant, Waited)>,
}

/// # Errors
///
/// Returns [`HostError::TimedOut`] when the command is still running at `timeout`.
pub fn local_output_within(command: Command, timeout: Duration) -> Result<Output, HostError> {
    output_within(command, timeout, Waited::Command)
}

/// # Errors
///
/// Returns [`HostError::Io`] when the command cannot run.
pub fn local_output(command: Command) -> Result<Output, HostError> {
    let limits = Limits {
        stderr_bytes: usize::MAX,
        deadline: None,
    };
    output_fed(command, None, &limits)
}

pub(crate) fn output_within(
    command: Command,
    timeout: Duration,
    waited: Waited,
) -> Result<Output, HostError> {
    output_fed_within(command, None, timeout, waited)
}

pub(crate) fn output_fed_within(
    command: Command,
    input: Option<&[u8]>,
    timeout: Duration,
    waited: Waited,
) -> Result<Output, HostError> {
    let limits = Limits {
        stderr_bytes: STDERR_LIMIT_BYTES,
        deadline: Some((Instant::now() + timeout, waited)),
    };
    output_fed(command, input, &limits)
}

fn output_fed(
    mut command: Command,
    input: Option<&[u8]>,
    limits: &Limits,
) -> Result<Output, HostError> {
    if input.is_some() {
        command.stdin(Stdio::piped());
    } else {
        command.stdin(Stdio::null());
    }
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        match stdin.write_all(input).and_then(|()| stdin.flush()) {
            Err(error) if error.kind() != ErrorKind::BrokenPipe => {
                stop(&mut child);
                return Err(error.into());
            }
            _ => {}
        }
    }
    let (sender, chunks) = sync_channel(QUEUED_CHUNKS);
    if let Some(stdout) = child.stdout.take() {
        relay(stdout, Chunk::Out, sender.clone())?;
    }
    if let Some(stderr) = child.stderr.take() {
        relay(stderr, Chunk::Err, sender.clone())?;
    }
    drop(sender);
    collect(&mut child, &chunks, limits)
}

fn stop(child: &mut Child) {
    child.kill().ok();
    child.wait().ok();
}

fn relay(
    mut pipe: impl Read + Send + 'static,
    chunk: fn(Vec<u8>) -> Chunk,
    chunks: SyncSender<Chunk>,
) -> Result<(), HostError> {
    thread::Builder::new()
        .name(READER_THREAD.to_owned())
        .spawn(move || {
            let mut buffer = [0_u8; CHUNK_BYTES];
            loop {
                let read = match pipe.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(read) => read,
                    Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                    Err(_) => break,
                };
                if chunks.send(chunk(buffer[..read].to_vec())).is_err() {
                    break;
                }
            }
        })?;
    Ok(())
}

fn collect(
    child: &mut Child,
    chunks: &Receiver<Chunk>,
    limits: &Limits,
) -> Result<Output, HostError> {
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut exited: Option<ExitStatus> = None;
    loop {
        let patience = if exited.is_some() {
            PIPE_GRACE
        } else {
            EXIT_POLL
        };
        let left = limits.deadline.map_or(patience, |(deadline, _)| {
            deadline.saturating_duration_since(Instant::now())
        });
        match chunks.recv_timeout(patience.min(left)) {
            Ok(Chunk::Out(bytes)) => stdout.extend(bytes),
            Ok(Chunk::Err(bytes)) => {
                let room = limits.stderr_bytes.saturating_sub(stderr.len());
                stderr.extend(bytes.into_iter().take(room));
            }
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) if exited.is_some() => {
                tracing::debug!("another process still holds the pipes of a finished command");
                break;
            }
            Err(RecvTimeoutError::Timeout) => exited = child.try_wait()?,
        }
        if let Some((deadline, waited)) = limits.deadline {
            if Instant::now() >= deadline {
                if exited.is_some() {
                    break;
                }
                stop(child);
                return Err(HostError::TimedOut(waited));
            }
        }
    }
    let status = match exited {
        Some(status) => status,
        None => child.wait()?,
    };
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_command_that_hangs_is_stopped_at_its_deadline() {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "sleep 30"]);
        let started = Instant::now();
        let result = output_within(command, Duration::from_millis(300), Waited::Command);
        assert!(matches!(result, Err(HostError::TimedOut(Waited::Command))));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_finished_command_is_answered_while_another_process_holds_its_pipes(
    ) -> Result<(), HostError> {
        let held = || {
            let mut command = Command::new("/bin/sh");
            command.args(["-c", "sleep 8 & printf out; printf err >&2; exit 4"]);
            command
        };
        let limit = Duration::from_secs(5);
        for run in [
            |command, limit| local_output_within(command, limit),
            |command, _| local_output(command),
        ] {
            let started = Instant::now();
            let output = run(held(), limit)?;
            assert!(started.elapsed() < limit);
            assert_eq!(output.stdout, b"out");
            assert_eq!(output.stderr, b"err");
            assert_eq!(output.status.code(), Some(4));
        }
        Ok(())
    }

    #[test]
    fn the_input_is_written_then_closed() -> Result<(), HostError> {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "cat"]);
        let output = output_fed_within(
            command,
            Some(b"fed\n"),
            Duration::from_secs(10),
            Waited::Command,
        )?;
        assert_eq!(output.stdout, b"fed\n");
        Ok(())
    }

    #[test]
    fn output_is_kept_and_stderr_is_bounded() -> Result<(), HostError> {
        let mut command = Command::new("/bin/sh");
        command.args([
            "-c",
            "printf out; head -c 100000 /dev/zero | tr '\\0' e >&2; exit 4",
        ]);
        let output = output_within(command, Duration::from_secs(10), Waited::Command)?;
        assert_eq!(output.stdout, b"out");
        assert_eq!(output.stderr.len(), 16 * 1024);
        assert_eq!(output.status.code(), Some(4));
        Ok(())
    }

    #[test]
    fn a_command_without_input_gets_a_null_stdin() -> Result<(), HostError> {
        let mut command = Command::new("/bin/sh");
        command
            .args(["-c", "test /dev/fd/0 -ef /dev/null"])
            .stdin(Stdio::piped());
        let output = output_within(command, Duration::from_secs(5), Waited::Command)?;
        assert!(output.status.success());
        Ok(())
    }
}
