use std::io::{self, BufRead as _, BufReader, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender};

use krad_artifacts::wire::EngineMsg;

use super::Event;
use crate::note;

const LINE_END: u8 = b'\n';

pub(super) fn accept(
    socket: &Path,
    events: Sender<Event>,
    outbox: Receiver<EngineMsg>,
) -> io::Result<()> {
    let listener = UnixListener::bind(socket)?;
    std::thread::Builder::new().spawn(move || {
        if let Err(error) = listen(&listener, &events, outbox) {
            note(&error.to_string());
        }
        drop(events.send(Event::HostGone));
    })?;
    Ok(())
}

fn listen(
    listener: &UnixListener,
    events: &Sender<Event>,
    outbox: Receiver<EngineMsg>,
) -> io::Result<()> {
    let (stream, _) = listener.accept()?;
    let writer = stream.try_clone()?;
    std::thread::Builder::new().spawn(move || write_all(writer, &outbox))?;
    for line in BufReader::new(stream).lines() {
        match serde_json::from_str(&line?) {
            Ok(message) => {
                if events.send(Event::Host(message)).is_err() {
                    break;
                }
            }
            Err(error) => note(&format!("unread message: {error}")),
        }
    }
    Ok(())
}

fn write_all(mut stream: UnixStream, outbox: &Receiver<EngineMsg>) {
    for message in outbox {
        let Ok(mut line) = serde_json::to_vec(&message) else {
            continue;
        };
        line.push(LINE_END);
        if stream.write_all(&line).is_err() {
            return;
        }
    }
}
