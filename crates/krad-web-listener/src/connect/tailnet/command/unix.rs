use std::io::{self, ErrorKind, Read as _};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt as _;
use std::process::{Child, Command, Stdio};

use super::{end_child, ended_within, Arrived, KILL_WAIT};

const KILL_PROGRAM: &str = "kill";
const KILL_SIGNAL: &str = "-KILL";
const END_OF_OPTIONS: &str = "--";
const OWN_GROUP: i32 = 0;
const NOT_KILLED: &str = "kill refused the process group";
const KILL_TIMED_OUT: &str = "kill did not end in time";

pub(super) struct Output(UnixStream);

impl Output {
    fn pair() -> io::Result<(Self, Stdio)> {
        let (ours, theirs) = UnixStream::pair()?;
        ours.set_nonblocking(true)?;
        Ok((Self(ours), Stdio::from(OwnedFd::from(theirs))))
    }

    pub(super) fn read(&mut self, chunk: &mut [u8]) -> io::Result<Arrived> {
        match self.0.read(chunk) {
            Ok(0) => Ok(Arrived::End),
            Ok(length) => Ok(Arrived::Bytes(length)),
            Err(error)
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) =>
            {
                Ok(Arrived::Nothing)
            }
            Err(error) => Err(error),
        }
    }
}

pub(super) struct Family {
    group: String,
}

impl Family {
    pub(super) fn end(&self) -> io::Result<()> {
        end_group(Command::new(KILL_PROGRAM).args([KILL_SIGNAL, END_OF_OPTIONS, &self.group]))
    }
}

fn end_group(kill: &mut Command) -> io::Result<()> {
    let mut kill = kill
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    match ended_within(&mut kill, KILL_WAIT)? {
        Some(status) if status.success() => Ok(()),
        Some(status) => Err(io::Error::other(format!("{NOT_KILLED}: {status}"))),
        None => {
            end_child(&mut kill);
            Err(io::Error::new(ErrorKind::TimedOut, KILL_TIMED_OUT))
        }
    }
}

pub(super) fn start(command: &mut Command) -> io::Result<(Child, Family, [Output; 2])> {
    let (stdout, child_stdout) = Output::pair()?;
    let (stderr, child_stderr) = Output::pair()?;
    let spawned = command
        .process_group(OWN_GROUP)
        .stdout(child_stdout)
        .stderr(child_stderr)
        .spawn();
    command.stdout(Stdio::null()).stderr(Stdio::null());
    let child = spawned?;
    let group = format!("-{}", child.id());
    Ok((child, Family { group }, [stdout, stderr]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn a_refused_kill_is_reported() {
        assert!(end_group(&mut Command::new("false")).is_err());
        assert!(end_group(&mut Command::new("krad-no-such-program")).is_err());
        assert!(end_group(&mut Command::new("true")).is_ok());
    }

    #[test]
    fn a_kill_that_hangs_is_given_up() {
        let start = Instant::now();
        let ended = end_group(Command::new("sleep").arg("60"));
        assert_eq!(
            ended.err().map(|error| error.kind()),
            Some(ErrorKind::TimedOut)
        );
        assert!(start.elapsed() < KILL_WAIT * 4);
    }
}
