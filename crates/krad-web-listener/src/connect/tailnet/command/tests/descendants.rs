use super::*;
use std::fs;
use std::path::{Path, PathBuf};

#[cfg(not(windows))]
const WAITING_PARENT: [&str; 4] = ["sh", "-c", "sleep 60 & echo $! > \"$0\"; wait", ""];
#[cfg(windows)]
const WAITING_PARENT: [&str; 4] = ["cmd", "/C", "ping -n 60 127.0.0.1 2>", " & exit"];
#[cfg(not(windows))]
const GONE_PARENT: [&str; 4] = ["sh", "-c", "sleep 60 & echo $! > \"$0\"", ""];
#[cfg(windows)]
const GONE_PARENT: [&str; 4] = ["cmd", "/C", "start /b ping -n 60 127.0.0.1 2>", ""];

struct Trace(PathBuf);

impl Trace {
    fn new(name: &str) -> Self {
        Self(std::env::temp_dir().join(format!("krad-descendant-{name}-{}", std::process::id())))
    }
}

impl Drop for Trace {
    fn drop(&mut self) {
        fs::remove_file(&self.0).ok();
    }
}

#[cfg(not(windows))]
fn family(line: [&str; 4], trace: &Path) -> Command {
    let mut command = program(&line[..3]);
    command.arg(trace);
    command
}

#[cfg(windows)]
fn family(line: [&str; 4], trace: &Path) -> Command {
    use std::os::windows::process::CommandExt as _;

    let [shell, flag, before, after] = line;
    let mut command = Command::new(shell);
    command
        .arg(flag)
        .raw_arg(format!("{before}{}{after}", trace.display()));
    command
}

#[cfg(not(windows))]
fn is_alive(trace: &Path) -> bool {
    fs::read_to_string(trace).is_ok_and(|id| {
        Command::new("ps")
            .args(["-o", "stat=", "-p", id.trim()])
            .output()
            .is_ok_and(|state| state.status.success() && !state.stdout.starts_with(b"Z"))
    })
}

#[cfg(windows)]
fn is_alive(trace: &Path) -> bool {
    trace.exists() && fs::remove_file(trace).is_err()
}

fn becomes(expected: bool, trace: &Path) -> bool {
    let deadline = Instant::now() + PROMPT;
    while is_alive(trace) != expected {
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
    true
}

fn cancelled_with(line: [&str; 4], name: &str) -> io::Result<()> {
    let trace = Trace::new(name);
    let cancel = Cancellation::default();
    let running = cancel.clone();
    let mut command = family(line, &trace.0);
    let runner = thread::spawn(move || run(&mut command, LONG, &running));
    assert!(becomes(true, &trace.0), "the descendant did not start");
    let start = Instant::now();
    cancel.cancel();
    let ended = runner
        .join()
        .map_err(|_| io::Error::other("the runner panicked"))?;
    assert_eq!(
        ended.err().map(|error| error.kind()),
        Some(io::ErrorKind::Interrupted)
    );
    assert!(start.elapsed() < PROMPT);
    assert!(becomes(false, &trace.0), "the descendant outlived it");
    Ok(())
}

#[test]
fn cancelling_ends_what_the_program_started() -> io::Result<()> {
    cancelled_with(WAITING_PARENT, "waiting")
}

#[test]
fn cancelling_ends_what_an_ended_program_left_behind() -> io::Result<()> {
    cancelled_with(GONE_PARENT, "gone")
}

#[test]
fn the_time_limit_ends_what_the_program_started() {
    let trace = Trace::new("limit");
    let ended = run(
        &mut family(WAITING_PARENT, &trace.0),
        Duration::from_secs(1),
        &Cancellation::default(),
    );
    assert_eq!(
        ended.err().map(|error| error.kind()),
        Some(io::ErrorKind::TimedOut)
    );
    assert!(trace.0.exists(), "the descendant did not start");
    assert!(becomes(false, &trace.0), "the descendant outlived it");
}
