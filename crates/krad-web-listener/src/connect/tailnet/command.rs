#[cfg(not(windows))]
#[path = "command/unix.rs"]
mod platform;
#[cfg(windows)]
#[path = "command/windows.rs"]
mod platform;

use std::io;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::connect::cancellation::Cancellation;

const POLL: Duration = Duration::from_millis(20);
const KILL_WAIT: Duration = Duration::from_secs(2);
const CHUNK_BYTES: usize = 16 * 1024;
const OUTPUT_LIMIT_BYTES: usize = 32 * 1024 * 1024;
const CANCELLED: &str = "Tailscale was cancelled";
const TIMED_OUT: &str = "Tailscale did not answer in time; open it and try again";
const TOO_MUCH_OUTPUT: &str = "Tailscale answered with too much output";

enum Arrived {
    Nothing,
    Bytes(usize),
    End,
}

struct Collected {
    output: platform::Output,
    bytes: Vec<u8>,
    ended: bool,
}

impl Collected {
    const fn new(output: platform::Output) -> Self {
        Self {
            output,
            bytes: Vec::new(),
            ended: false,
        }
    }

    fn collect(&mut self) -> io::Result<bool> {
        if self.ended {
            return Ok(false);
        }
        let mut chunk = [0; CHUNK_BYTES];
        match self.output.read(&mut chunk)? {
            Arrived::Nothing => Ok(false),
            Arrived::End => {
                self.ended = true;
                Ok(false)
            }
            Arrived::Bytes(length) => {
                if self.bytes.len() + length > OUTPUT_LIMIT_BYTES {
                    return Err(io::Error::other(TOO_MUCH_OUTPUT));
                }
                self.bytes.extend_from_slice(&chunk[..length]);
                Ok(true)
            }
        }
    }
}

fn ended_within(child: &mut Child, limit: Duration) -> io::Result<Option<ExitStatus>> {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        if Instant::now() >= deadline {
            return Ok(None);
        }
        thread::sleep(POLL);
    }
}

fn end_child(child: &mut Child) {
    if let Err(error) = child.kill() {
        tracing::debug!(%error, "a program had already ended");
    }
    match ended_within(child, KILL_WAIT) {
        Ok(Some(_)) => {}
        Ok(None) => tracing::warn!("a program did not end after it was killed"),
        Err(error) => tracing::warn!(%error, "a killed program could not be waited for"),
    }
}

struct Running {
    child: Child,
    family: platform::Family,
    reaped: bool,
}

impl Running {
    fn ended(&mut self) -> io::Result<Option<ExitStatus>> {
        let status = self.child.try_wait()?;
        self.reaped = status.is_some();
        Ok(status)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if self.reaped {
            return;
        }
        if let Err(error) = self.family.end() {
            tracing::warn!(%error, "the programs tailscale started could not be ended");
        }
        end_child(&mut self.child);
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
    let (child, family, outputs) = platform::start(command.stdin(Stdio::null()))?;
    let mut running = Running {
        child,
        family,
        reaped: false,
    };
    let [mut stdout, mut stderr] = outputs.map(Collected::new);
    loop {
        let arrived = [stdout.collect()?, stderr.collect()?].contains(&true);
        if stdout.ended && stderr.ended {
            if let Some(status) = running.ended()? {
                return Ok(Output {
                    status,
                    stdout: stdout.bytes,
                    stderr: stderr.bytes,
                });
            }
        }
        if cancel.wait(if arrived { Duration::ZERO } else { POLL }) {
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
    #[cfg(windows)]
    const ENDLESS: [&str; 3] = ["cmd", "/C", "for /L %i in (1,0,2) do @echo 0123456789"];
    #[cfg(not(windows))]
    const ENDLESS: [&str; 1] = ["yes"];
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
    fn a_program_that_floods_its_output_can_still_be_cancelled() {
        let cancel = Cancellation::default();
        let running = cancel.clone();
        let runner = thread::spawn(move || run(&mut program(&ENDLESS), LONG, &running));
        thread::sleep(Duration::from_millis(100));
        let start = Instant::now();
        cancel.cancel();
        assert!(runner.join().is_ok_and(|ended| ended.is_err()));
        assert!(start.elapsed() < PROMPT);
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

    mod descendants;
}
