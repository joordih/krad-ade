use std::hash::{BuildHasher as _, RandomState};
use std::io::{self, BufRead as _, BufReader, Write as _};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{Engine, EngineError, Heard};
use crate::mach::FrameListener;
use crate::wire::HostMsg;

const CONNECT_LIMIT: Duration = Duration::from_secs(20);
const CONNECT_RETRY: Duration = Duration::from_millis(5);
const STOP_LIMIT: Duration = Duration::from_secs(5);
const STOP_POLL: Duration = Duration::from_millis(20);
const WRITER_THREAD: &str = "krad-artifacts-writer";
const READER_THREAD: &str = "krad-artifacts-reader";
const SOCKET_ARGUMENT: &str = "--socket";
const LINE_END: u8 = b'\n';

impl Engine {
    /// # Errors
    ///
    /// Fails when the engine cannot be started, closes or does not answer in time.
    #[tracing::instrument(skip_all)]
    pub fn start(
        program: &Path,
        hear: impl Fn(Heard) + Send + Sync + 'static,
    ) -> Result<Self, EngineError> {
        let hear = Arc::new(hear);
        let nonce = RandomState::new().hash_one(std::process::id());
        let on_frame = Arc::clone(&hear);
        let frames = FrameListener::start(&format!("krad.artifacts.{nonce:016x}"), move |frame| {
            on_frame(Heard::Frame(frame));
        })?;
        let socket = std::env::temp_dir().join(format!("krad-{nonce:016x}.sock"));
        let (child, stream) = connect(program, &socket)?;
        stream
            .set_write_timeout(Some(STOP_LIMIT))
            .map_err(EngineError::Start)?;
        let reader = stream.try_clone().map_err(EngineError::Start)?;
        let (outbox, messages) = mpsc::channel();
        std::thread::Builder::new()
            .name(WRITER_THREAD.to_owned())
            .spawn(move || write(stream, child, &messages))
            .map_err(EngineError::Start)?;
        std::thread::Builder::new()
            .name(READER_THREAD.to_owned())
            .spawn(move || read(reader, &*hear))
            .map_err(EngineError::Start)?;
        let engine = Self { outbox, frames };
        engine.send(HostMsg::Hello {
            frames: engine.frames.name().to_owned(),
        })?;
        Ok(engine)
    }
}

struct EngineProcess(Child);

impl Drop for EngineProcess {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(Some(_))) {
            return;
        }
        if let Err(error) = self.0.kill() {
            tracing::debug!(%error, "the artifact engine could not be ended");
        }
        if let Err(error) = self.0.wait() {
            tracing::warn!(%error, "the artifact engine could not be reaped");
        }
    }
}

fn connect(program: &Path, socket: &Path) -> Result<(EngineProcess, UnixStream), EngineError> {
    let mut child = EngineProcess(
        Command::new(program)
            .arg(SOCKET_ARGUMENT)
            .arg(socket)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(EngineError::Start)?,
    );
    let started = Instant::now();
    loop {
        if let Ok(stream) = UnixStream::connect(socket) {
            drop(std::fs::remove_file(socket));
            return Ok((child, stream));
        }
        match child.0.try_wait() {
            Ok(Some(_)) => return Err(EngineError::Left),
            Err(error) => return Err(EngineError::Start(error)),
            Ok(None) if started.elapsed() > CONNECT_LIMIT => return Err(EngineError::Silent),
            Ok(None) => std::thread::sleep(CONNECT_RETRY),
        }
    }
}

fn write_line(stream: &mut UnixStream, message: &HostMsg) -> io::Result<()> {
    let mut line = serde_json::to_vec(message).map_err(io::Error::other)?;
    line.push(LINE_END);
    stream.write_all(&line)
}

fn write(mut stream: UnixStream, mut child: EngineProcess, messages: &Receiver<HostMsg>) {
    let broken = messages
        .iter()
        .find_map(|message| write_line(&mut stream, &message).err());
    let asked = match broken {
        Some(error) => Err(error),
        None => write_line(&mut stream, &HostMsg::Shutdown),
    };
    if let Err(error) = asked {
        tracing::debug!(%error, "the artifact engine left before it was stopped");
    }
    let stopping = Instant::now();
    while stopping.elapsed() < STOP_LIMIT {
        if matches!(child.0.try_wait(), Ok(Some(_))) {
            return;
        }
        std::thread::sleep(STOP_POLL);
    }
    tracing::warn!("the artifact engine did not stop when asked");
}

fn read(stream: UnixStream, hear: &impl Fn(Heard)) {
    for line in BufReader::new(stream).lines().map_while(Result::ok) {
        match serde_json::from_str(&line) {
            Ok(message) => hear(Heard::Message(message)),
            Err(error) => tracing::debug!(%error, "unread message of the artifact engine"),
        }
    }
    hear(Heard::Stopped);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropping_the_process_during_startup_closes_its_stream() -> io::Result<()> {
        use std::io::Read as _;
        use std::os::fd::OwnedFd;

        let (mut reader, writer) = UnixStream::pair()?;
        reader.set_read_timeout(Some(STOP_LIMIT))?;
        let child = Command::new("/bin/cat")
            .stdin(Stdio::piped())
            .stdout(Stdio::from(OwnedFd::from(writer)))
            .spawn()?;
        let mut process = EngineProcess(child);
        let _input = process.0.stdin.take();
        drop(process);
        assert_eq!(reader.read(&mut [0])?, 0);
        Ok(())
    }

    #[test]
    fn a_program_that_leaves_is_told_apart_from_a_missing_one() {
        let left = Engine::start(Path::new("/usr/bin/true"), |_| {});
        assert!(matches!(left, Err(EngineError::Left)), "{left:?}");
        let missing = Engine::start(Path::new("/nowhere/engine"), |_| {});
        assert!(matches!(missing, Err(EngineError::Start(_))), "{missing:?}");
    }
}
