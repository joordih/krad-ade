#[path = "windows/job.rs"]
mod job;
#[path = "windows/suspended.rs"]
mod suspended;

use std::ffi::c_void;
use std::io::{self, ErrorKind, Read};
use std::os::windows::io::{AsRawHandle, RawHandle};
use std::os::windows::process::CommandExt as _;
use std::process::{Child, ChildStderr, ChildStdout, Command, Stdio};
use std::ptr;

use self::job::Job;
use self::suspended::{resume, CREATE_SUSPENDED};
use super::{end_child, Arrived};

const NO_OUTPUT: &str = "the output of Tailscale could not be read";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn PeekNamedPipe(
        pipe: RawHandle,
        buffer: *mut c_void,
        size: u32,
        read: *mut u32,
        available: *mut u32,
        left: *mut u32,
    ) -> i32;
}

fn checked(succeeded: i32) -> io::Result<()> {
    if succeeded == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn available(pipe: &impl AsRawHandle) -> io::Result<usize> {
    let mut available = 0;
    // SAFETY: the handle is borrowed from an open pipe for the whole call, `available` is a valid
    // place to write to, and the null pointers are what a call that copies no data takes.
    let peeked = unsafe {
        PeekNamedPipe(
            pipe.as_raw_handle(),
            ptr::null_mut(),
            0,
            ptr::null_mut(),
            &raw mut available,
            ptr::null_mut(),
        )
    };
    checked(peeked)?;
    usize::try_from(available).map_err(io::Error::other)
}

pub(super) enum Output {
    Stdout(ChildStdout),
    Stderr(ChildStderr),
}

fn read_arrived(pipe: &mut (impl Read + AsRawHandle), chunk: &mut [u8]) -> io::Result<Arrived> {
    let length = match available(pipe) {
        Ok(0) => return Ok(Arrived::Nothing),
        Ok(available) => available.min(chunk.len()),
        Err(error) if error.kind() == ErrorKind::BrokenPipe => return Ok(Arrived::End),
        Err(error) => return Err(error),
    };
    match pipe.read(&mut chunk[..length])? {
        0 => Ok(Arrived::End),
        length => Ok(Arrived::Bytes(length)),
    }
}

impl Output {
    pub(super) fn read(&mut self, chunk: &mut [u8]) -> io::Result<Arrived> {
        match self {
            Self::Stdout(pipe) => read_arrived(pipe, chunk),
            Self::Stderr(pipe) => read_arrived(pipe, chunk),
        }
    }
}

pub(super) struct Family(Job);

impl Family {
    pub(super) fn end(&self) -> io::Result<()> {
        self.0.end()
    }
}

fn start_held(
    command: &mut Command,
    hold: impl FnOnce(&Child) -> io::Result<Job>,
) -> io::Result<(Child, Family, [Output; 2])> {
    let mut child = command
        .creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let guarded = hold(&child).and_then(|job| {
        let (stdout, stderr) = child
            .stdout
            .take()
            .zip(child.stderr.take())
            .ok_or_else(|| io::Error::other(NO_OUTPUT))?;
        resume(&child)?;
        Ok((
            Family(job),
            [Output::Stdout(stdout), Output::Stderr(stderr)],
        ))
    });
    match guarded {
        Ok((family, outputs)) => Ok((child, family, outputs)),
        Err(error) => {
            end_child(&mut child);
            Err(error)
        }
    }
}

pub(super) fn start(command: &mut Command) -> io::Result<(Child, Family, [Output; 2])> {
    start_held(command, Job::holding)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_program_that_cannot_be_held_never_runs() {
        let trace = std::env::temp_dir().join(format!("krad-unheld-{}", std::process::id()));
        let mut command = Command::new("cmd");
        command.raw_arg(format!("/C echo ran> {}", trace.display()));
        let mut started = None;
        let refused = start_held(&mut command, |child| {
            started = Some(child.id());
            Err(ErrorKind::PermissionDenied.into())
        });
        assert_eq!(
            refused.err().map(|error| error.kind()),
            Some(ErrorKind::PermissionDenied)
        );
        assert!(started.is_some());
        std::thread::sleep(Duration::from_millis(300));
        assert!(!trace.exists(), "the program ran unprotected");
    }

    #[test]
    fn an_ended_program_cannot_be_held() -> io::Result<()> {
        let mut child = Command::new("cmd")
            .args(["/C", "exit"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?;
        child.wait()?;
        assert!(Job::holding(&child).is_err());
        Ok(())
    }
}
