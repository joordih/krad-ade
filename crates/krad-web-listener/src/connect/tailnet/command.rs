use std::io::{self, Read};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use crate::connect::cancellation::Cancellation;

const POLL: Duration = Duration::from_millis(20);
const KILL_WAIT: Duration = Duration::from_secs(2);
const OUTPUT_THREAD: &str = "krad-tailscale-output";
const CANCELLED: &str = "Tailscale was cancelled";
const TIMED_OUT: &str = "Tailscale did not answer in time; open it and try again";
const NO_OUTPUT: &str = "the output of Tailscale could not be read";

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(Some(_))) {
            return;
        }
        if let Err(error) = self.0.kill() {
            tracing::debug!(%error, "tailscale had already ended");
        }
        let deadline = Instant::now() + KILL_WAIT;
        while matches!(self.0.try_wait(), Ok(None)) {
            if Instant::now() >= deadline {
                tracing::warn!("tailscale did not end after it was killed");
                return;
            }
            thread::sleep(POLL);
        }
    }
}

struct Collected {
    arriving: Receiver<io::Result<Vec<u8>>>,
    bytes: Option<Vec<u8>>,
}

impl Collected {
    fn start(pipe: Option<impl Read + Send + 'static>) -> io::Result<Self> {
        let mut pipe = pipe.ok_or_else(|| io::Error::other(NO_OUTPUT))?;
        let (send, arriving) = sync_channel(1);
        thread::Builder::new()
            .name(OUTPUT_THREAD.to_owned())
            .spawn(move || {
                let mut bytes = Vec::new();
                let read = pipe.read_to_end(&mut bytes).map(|_| bytes);
                if send.send(read).is_err() {
                    tracing::debug!("the output of an abandoned tailscale was dropped");
                }
            })?;
        Ok(Self {
            arriving,
            bytes: None,
        })
    }

    fn complete(&mut self) -> io::Result<bool> {
        if self.bytes.is_none() {
            self.bytes = match self.arriving.try_recv() {
                Ok(read) => Some(read?),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => return Err(io::Error::other(NO_OUTPUT)),
            };
        }
        Ok(self.bytes.is_some())
    }

    fn into_bytes(self) -> Vec<u8> {
        self.bytes.unwrap_or_default()
    }
}

pub(super) fn cancelled() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, CANCELLED)
}

pub(super) fn run(
    command: &mut Command,
    limit: Duration,
    cancel: &Cancellation,
) -> io::Result<Output> {
    if cancel.is_cancelled() {
        return Err(cancelled());
    }
    let deadline = Instant::now() + limit;
    let mut running = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map(Running)?;
    let mut stdout = Collected::start(running.0.stdout.take())?;
    let mut stderr = Collected::start(running.0.stderr.take())?;
    loop {
        let written = stdout.complete()? && stderr.complete()?;
        if let Some(status) = running.0.try_wait()?.filter(|_| written) {
            return Ok(Output {
                status,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            });
        }
        if cancel.wait(POLL) {
            return Err(cancelled());
        }
        if Instant::now() >= deadline {
            return Err(io::Error::new(io::ErrorKind::TimedOut, TIMED_OUT));
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[cfg(windows)]
    const SLOW: [&str; 4] = ["ping", "-n", "60", "127.0.0.1"];
    #[cfg(not(windows))]
    const SLOW: [&str; 2] = ["sleep", "60"];
    #[cfg(windows)]
    const TALKATIVE: [&str; 3] = [
        "cmd",
        "/C",
        "(for /L %i in (1,1,20000) do @echo 0123456789) & exit 3",
    ];
    #[cfg(not(windows))]
    const TALKATIVE: [&str; 3] = ["sh", "-c", "yes 0123456789 | head -n 20000; exit 3"];
    const LINES: usize = 20_000;
    const LONG: Duration = Duration::from_mins(1);
    pub(in crate::connect::tailnet) const PROMPT: Duration = Duration::from_secs(10);

    fn program(line: &[&str]) -> Command {
        let mut command = Command::new(line[0]);
        command.args(&line[1..]);
        command
    }

    pub(in crate::connect::tailnet) fn slow_program() -> Command {
        program(&SLOW)
    }

    #[test]
    fn a_program_that_never_answers_is_ended_at_its_limit() {
        let start = Instant::now();
        let ended = run(
            &mut slow_program(),
            Duration::from_millis(100),
            &Cancellation::default(),
        );
        assert_eq!(
            ended.err().map(|error| error.kind()),
            Some(io::ErrorKind::TimedOut)
        );
        assert!(start.elapsed() < PROMPT);
    }

    #[test]
    fn a_cancelled_program_ends_at_once_and_a_cancelled_run_starts_none() {
        let cancel = Cancellation::default();
        let running = cancel.clone();
        let start = Instant::now();
        let runner = thread::spawn(move || run(&mut slow_program(), LONG, &running));
        thread::sleep(Duration::from_millis(100));
        cancel.cancel();
        let kind = |ended: io::Result<Output>| ended.err().map(|error| error.kind());
        assert_eq!(
            runner.join().ok().and_then(kind),
            Some(io::ErrorKind::Interrupted)
        );
        assert!(start.elapsed() < PROMPT);
        assert_eq!(
            kind(run(
                &mut Command::new("krad-no-such-program"),
                LONG,
                &cancel
            )),
            Some(io::ErrorKind::Interrupted)
        );
    }

    #[test]
    fn a_dropped_program_is_really_gone() -> TestResult {
        let mut child = slow_program().stdout(Stdio::piped()).spawn()?;
        let mut output = child.stdout.take().ok_or("no output")?;
        drop(Running(child));
        let start = Instant::now();
        io::copy(&mut output, &mut io::sink())?;
        assert!(start.elapsed() < PROMPT);
        Ok(())
    }

    #[test]
    fn more_output_than_a_pipe_holds_arrives_with_the_exit_code() -> TestResult {
        let output = run(&mut program(&TALKATIVE), LONG, &Cancellation::default())?;
        assert_eq!(
            output.stdout.split(|byte| *byte == b'\n').count(),
            LINES + 1
        );
        assert_eq!(output.status.code(), Some(3));
        Ok(())
    }
}
