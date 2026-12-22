use futures::FutureExt as _;
use krad_domain::{InstallId, PairingPermission, PairingPermissions};
use krad_protocol::{
    read_frame, write_frame, BusCommand, Command, ErrorCode, Frame, Hello, Message,
    ProtocolRevision, Reply, RequestId, Scope, Seq, TerminalCommand, Welcome,
};
use std::io::{BufReader, BufWriter, Read, Write};
use std::sync::Arc;
use std::time::Duration;

use super::delegating::{take_delegations, Delegations};
use super::listener::Stream;
use super::outbox::{Answers, Outbox};
use super::pairing_requests::answer_pairing;
use super::relaying::Relays;
use super::server::{ConnectionKey, RuntimeServer, UnpairedSlot};
use super::watching::{unwatch_terminal, watch_terminal, Watches};
use crate::pairings::authorize;

const STARTS_WITH_HELLO: &str = "a runtime connection starts with hello";
const NOT_PAIRED: &str = "this installation is not paired with the cloud runner";
const NOT_ALLOWED: &str = "this pairing does not allow that";
const UNKNOWN_MESSAGE: &str = "this runtime does not know that message";
const ALREADY_FOLLOWING: &str = "this connection already follows the runtime";
const NO_DELEGATIONS: &str = "this connection does not take the delegated requests";
const ALREADY_DELEGATE: &str = "this connection already takes the delegated requests";
const FOREIGN_REQUEST: &str = "that request id is outside this connection's range";
const STOPPED: &str = "the runtime has stopped";
const TOO_MANY_UNPAIRED: &str = "too many unpaired connections are open";
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
const UNPAIRED_IDLE_TIMEOUT: Duration = Duration::from_secs(30);

pub(crate) enum Peer {
    Paired {
        install: InstallId,
        permissions: PairingPermissions,
    },
    Unpaired,
}

impl Peer {
    pub(crate) fn allows(&self, permission: PairingPermission) -> bool {
        match self {
            Self::Paired { permissions, .. } => permissions.allows(permission),
            Self::Unpaired => false,
        }
    }

    pub(crate) fn permissions(&self) -> PairingPermissions {
        match self {
            Self::Paired { permissions, .. } => permissions.clone(),
            Self::Unpaired => PairingPermissions::default(),
        }
    }
}

struct Greeted {
    peer: Peer,
    revision: ProtocolRevision,
    welcome: Welcome,
    _unpaired_slot: Option<UnpairedSlot>,
}

fn refused_message(code: ErrorCode, message: &str) -> Message {
    Message::Refused {
        code,
        message: message.to_owned(),
    }
}

struct Connection {
    server: Arc<RuntimeServer>,
    key: ConnectionKey,
    peer: Peer,
    welcome: Welcome,
    outbox: Outbox,
    answers: Answers,
    following: bool,
    delegations: Option<Delegations>,
    relays: Relays,
    watches: Arc<Watches>,
}

pub(crate) fn serve_connection(server: &Arc<RuntimeServer>, stream: impl Stream) {
    serve_connection_with_timeouts(server, stream, (HELLO_TIMEOUT, UNPAIRED_IDLE_TIMEOUT));
}

pub(crate) fn serve_connection_with_timeouts(
    server: &Arc<RuntimeServer>,
    stream: impl Stream,
    (hello_timeout, unpaired_idle_timeout): (Duration, Duration),
) {
    let (Ok(reading), Ok(kept), Ok(writing)) =
        (stream.try_clone(), stream.try_clone(), stream.try_clone())
    else {
        tracing::debug!("a runtime connection could not be shared between threads");
        return;
    };
    if let Err(error) = stream.set_read_timeout(Some(hello_timeout)) {
        tracing::debug!(%error, "a runtime connection could not set its hello timeout");
        return;
    }
    let mut input = BufReader::new(reading);
    let mut initial = BufWriter::new(writing);
    let key = server.next_key();
    let Some(Greeted {
        peer,
        revision,
        welcome,
        _unpaired_slot,
    }) = greet(server, key, &mut input, &mut initial)
    else {
        return;
    };
    drop(initial);
    let next_timeout = match &peer {
        Peer::Paired { .. } => None,
        Peer::Unpaired => Some(unpaired_idle_timeout),
    };
    if let Err(error) = stream.set_read_timeout(next_timeout) {
        tracing::debug!(%error, "a runtime connection could not update its read timeout");
        return;
    }
    let Some(outbox) = Outbox::start(stream, revision) else {
        return;
    };
    let Some(answers) = Answers::start(outbox.clone()) else {
        outbox.close();
        return;
    };
    if let Peer::Paired { install, .. } = &peer {
        server.admit(install, key, kept);
    }
    let mut connection = Connection {
        server: Arc::clone(server),
        key,
        peer,
        welcome,
        outbox,
        answers,
        following: false,
        delegations: None,
        relays: Relays::default(),
        watches: Arc::default(),
    };
    connection.serve(&mut input);
    connection.watches.close_all(&connection.server.handle);
    connection.outbox.close();
    if let Peer::Paired { install, .. } = &connection.peer {
        server.leave(install, key);
    }
}

fn write_initial(output: &mut impl Write, message: Message) -> bool {
    write_frame(output, &Frame::Message(Box::new(message))).is_ok() && output.flush().is_ok()
}

fn greet(
    server: &RuntimeServer,
    key: ConnectionKey,
    input: &mut impl Read,
    output: &mut impl Write,
) -> Option<Greeted> {
    let Ok(Some(Frame::Message(message))) = read_frame(input) else {
        let _ = write_initial(
            output,
            refused_message(ErrorCode::Invalid, STARTS_WITH_HELLO),
        );
        return None;
    };
    let Message::Hello(hello) = *message else {
        let _ = write_initial(
            output,
            refused_message(ErrorCode::Invalid, STARTS_WITH_HELLO),
        );
        return None;
    };
    let Some(peer) = peer_of(server, &hello) else {
        let _ = write_initial(output, refused_message(ErrorCode::Forbidden, NOT_PAIRED));
        return None;
    };
    let slot = if matches!(peer, Peer::Unpaired) {
        let Some(slot) = server.try_admit_unpaired() else {
            let _ = write_initial(output, refused_message(ErrorCode::Busy, TOO_MANY_UNPAIRED));
            return None;
        };
        Some(slot)
    } else {
        None
    };
    match server.handle.hello(&hello) {
        Ok(mut welcome) => {
            welcome.permissions = Some(peer.permissions());
            welcome.first_request = Some(key.first_request());
            if !write_initial(output, Message::Welcome(welcome.clone())) {
                return None;
            }
            Some(Greeted {
                peer,
                revision: hello.revision,
                welcome,
                _unpaired_slot: slot,
            })
        }
        Err(Reply::Refused { code, message }) => {
            let _ = write_initial(output, Message::Refused { code, message });
            None
        }
        Err(Reply::Accepted) => None,
    }
}

fn peer_of(server: &RuntimeServer, hello: &Hello) -> Option<Peer> {
    let Some(pairing) = &hello.pairing else {
        return Some(Peer::Unpaired);
    };
    let permissions = authorize(&server.root, pairing)?;
    Some(Peer::Paired {
        install: pairing.install.clone(),
        permissions,
    })
}

impl Connection {
    fn serve(&mut self, input: &mut impl Read) {
        loop {
            match read_frame(input) {
                Ok(Some(Frame::Message(message))) => self.take(*message),
                Ok(Some(Frame::Terminal(_) | Frame::RunnerTerminal { .. })) => {
                    self.outbox
                        .send(refused_message(ErrorCode::Unsupported, UNKNOWN_MESSAGE));
                }
                Ok(None) => return,
                Err(error) => {
                    tracing::debug!(%error, "a runtime connection ended");
                    return;
                }
            }
        }
    }

    fn take(&mut self, message: Message) {
        match message {
            Message::Hello(_) => {
                self.outbox.send(Message::Welcome(self.welcome.clone()));
            }
            Message::Subscribe { since } => self.follow(since),
            Message::Command { id, command } => self.command(id, command),
            Message::AskSnapshot { id, scope } => self.snapshot(id, scope),
            Message::Pairing { id, command } => {
                let answer = answer_pairing(&self.server, &self.peer, command);
                self.outbox.send(answer.into_message(id));
            }
            Message::TakeDelegations => self.take_delegations(),
            Message::ViaRunner { runner, message } => {
                let held = self.peer.permissions();
                self.relays
                    .take(&self.server.handle, (&held, &self.outbox), runner, *message);
            }
            Message::Welcome(_)
            | Message::Delegated(_)
            | Message::Reply { .. }
            | Message::Answered { .. }
            | Message::Feed(_)
            | Message::Snapshot { .. }
            | Message::Paired { .. }
            | Message::Refused { .. }
            | Message::Unknown => {
                self.outbox
                    .send(refused_message(ErrorCode::Unsupported, UNKNOWN_MESSAGE));
            }
        }
    }

    fn reply(&self, id: RequestId, reply: Reply) {
        self.outbox.send(Message::Reply { id, reply });
    }

    fn follow(&mut self, since: Option<Seq>) {
        if !self.peer.allows(PairingPermission::Read) {
            self.outbox
                .send(refused_message(ErrorCode::Forbidden, NOT_ALLOWED));
            return;
        }
        if self.following {
            self.outbox
                .send(refused_message(ErrorCode::Busy, ALREADY_FOLLOWING));
            return;
        }
        self.following = true;
        match since {
            Some(since) => self.outbox.follow(self.server.handle.resume(since)),
            None => self.outbox.follow(self.server.handle.subscribe()),
        }
    }

    fn take_delegations(&mut self) {
        if !self.peer.allows(PairingPermission::Drive) {
            self.outbox
                .send(refused_message(ErrorCode::Forbidden, NOT_ALLOWED));
            return;
        }
        if self.delegations.is_some() {
            self.outbox
                .send(refused_message(ErrorCode::Busy, ALREADY_DELEGATE));
            return;
        }
        let delegations = Delegations::default();
        if let Some(refusal) = take_delegations(&self.server.handle, &self.outbox, &delegations) {
            self.outbox.send(refusal);
            return;
        }
        self.delegations = Some(delegations);
    }

    fn command(&self, id: RequestId, command: Command) {
        if !self.key.owns(id) {
            self.reply(id, Reply::refused(ErrorCode::Invalid, FOREIGN_REQUEST));
            return;
        }
        if !command.allowed(|permission| self.peer.allows(permission)) {
            self.reply(id, Reply::refused(ErrorCode::Forbidden, NOT_ALLOWED));
            return;
        }
        if let Command::Bus(BusCommand::Respond {
            delegation,
            response,
        }) = command
        {
            let reply = self.delegations.as_ref().map_or_else(
                || Reply::refused(ErrorCode::NotFound, NO_DELEGATIONS),
                |delegations| delegations.respond(delegation, response),
            );
            return self.reply(id, reply);
        }
        match command {
            Command::Terminal(TerminalCommand::Watch { terminal }) => {
                let sinks = (&self.outbox, &self.answers, &self.watches);
                return watch_terminal(&self.server.handle, sinks, id, terminal);
            }
            Command::Terminal(TerminalCommand::Unwatch { terminal }) => {
                let reply = unwatch_terminal(&self.server.handle, &self.watches, terminal);
                return self.reply(id, reply);
            }
            _ => {}
        }
        let (pending_reply, pending_answer) = self.server.handle.send_asking(id, command);
        let outbox = self.outbox.clone();
        self.answers.wait_for(
            async move {
                let reply = pending_reply
                    .await
                    .unwrap_or_else(|_| Reply::refused(ErrorCode::Unavailable, STOPPED));
                let accepted = reply == Reply::Accepted;
                if !outbox.send(Message::Reply { id, reply }) || !accepted {
                    return None;
                }
                pending_answer.await.ok().map(|answer| Message::Answered {
                    id,
                    answer: Box::new(answer),
                })
            }
            .boxed(),
        );
    }

    fn snapshot(&self, id: RequestId, scope: Scope) {
        if !self.peer.allows(PairingPermission::Read) {
            self.reply(id, Reply::refused(ErrorCode::Forbidden, NOT_ALLOWED));
            return;
        }
        let pending = self.server.handle.snapshot(scope);
        self.answers.wait_for(
            pending
                .map(move |snapshot| match snapshot {
                    Ok(snapshot) => Some(Message::Snapshot {
                        id,
                        snapshot: Box::new(snapshot),
                    }),
                    Err(_) => Some(Message::Reply {
                        id,
                        reply: Reply::refused(ErrorCode::Unavailable, STOPPED),
                    }),
                })
                .boxed(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_runtime::{Runtime, RuntimeSetup};
    use std::os::unix::net::UnixStream;
    use std::thread;

    #[test]
    fn slow_hello_times_out_and_excess_unpaired_peers_are_refused(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let runtime = Runtime::start(RuntimeSetup::default())?;
        let root = std::env::temp_dir().join(format!("krad-conn-hard-{}", std::process::id()));
        let server = RuntimeServer::new(runtime, &root);

        let (server_end, mut client_end) = UnixStream::pair()?;
        let serving = Arc::clone(&server);
        let thread_handle = thread::spawn(move || {
            serve_connection_with_timeouts(
                &serving,
                server_end,
                (Duration::from_millis(40), Duration::from_millis(40)),
            );
        });
        let Some(Frame::Message(message)) = read_frame(&mut client_end)? else {
            return Err("expected hello timeout refusal".into());
        };
        assert!(matches!(
            *message,
            Message::Refused {
                code: ErrorCode::Invalid,
                ..
            }
        ));
        thread_handle.join().map_err(|_| "server thread panicked")?;

        let mut held = Vec::new();
        while let Some(slot) = server.try_admit_unpaired() {
            held.push(slot);
        }
        let (server_end, mut client_end) = UnixStream::pair()?;
        let serving = Arc::clone(&server);
        let busy_thread = thread::spawn(move || serve_connection(&serving, server_end));
        let mut client_write = BufWriter::new(client_end.try_clone()?);
        write_frame(
            &mut client_write,
            &Frame::Message(Box::new(Message::Hello(Hello::new("test")))),
        )?;
        client_write.flush()?;
        let Some(Frame::Message(busy_msg)) = read_frame(&mut client_end)? else {
            return Err("expected busy refusal".into());
        };
        assert!(matches!(
            *busy_msg,
            Message::Refused {
                code: ErrorCode::Busy,
                ..
            }
        ));
        busy_thread.join().map_err(|_| "server thread panicked")?;
        drop(held);
        drop(std::fs::remove_dir_all(&root));
        Ok(())
    }
}
