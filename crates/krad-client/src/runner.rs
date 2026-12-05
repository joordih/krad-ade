mod feed_queue;
mod inbox;

use futures::channel::{mpsc, oneshot};
use futures::{FutureExt as _, Stream, StreamExt as _};
use krad_domain::CloudRunnerId;
use krad_protocol::{
    read_frame, write_frame, AgentRef, Answer as ProtocolAnswer, Command, ErrorCode, Frame, Hello,
    Message, PairingAnswer, PairingCommand, Reply, RequestId, Scope, Seq, Snapshot,
    TerminalCommand, Welcome,
};
use std::io::{BufReader, BufWriter, Read, Write};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::task::{Context, Poll};
use std::thread;
use std::time::Duration;

use self::feed_queue::feed_queue;
use self::inbox::{read_all, Awaiting, Waiting};
use crate::client::{Answer, ClientError, DelegatedFeed, Feeds, RuntimeClient, TerminalBytesFeed};

const WRITER_THREAD: &str = "krad-client-runner-writer";
const READER_THREAD: &str = "krad-client-runner-reader";
const NO_WELCOME: &str = "the runner did not welcome the client";
const WELCOME_TOO_SLOW: &str = "the runner did not welcome the client in time";
const CONNECT_LIMIT: Duration = Duration::from_secs(20);
const NO_THREAD: &str = "the runner client could not start its threads";
const FIRST_REQUEST: RequestId = RequestId(1);

#[derive(Clone)]
enum Outlet {
    Direct(Sender<Message>),
    Via {
        outbox: Sender<Message>,
        runner: CloudRunnerId,
    },
}

impl Outlet {
    fn send(&self, message: Message) -> bool {
        let sent = match self {
            Self::Direct(outbox) => outbox.send(message),
            Self::Via { outbox, runner } => outbox.send(Message::ViaRunner {
                runner: *runner,
                message: Box::new(message),
            }),
        };
        sent.is_ok()
    }

    const fn outbox(&self) -> &Sender<Message> {
        match self {
            Self::Direct(outbox) | Self::Via { outbox, .. } => outbox,
        }
    }
}

pub struct Runner {
    outbox: Outlet,
    waiting: Arc<Waiting>,
    next: Arc<AtomicU64>,
    welcome: Welcome,
}

struct WatchedTerminal {
    terminal: AgentRef,
    generation: u64,
    bytes: mpsc::UnboundedReceiver<Vec<u8>>,
    outbox: Outlet,
    next: Arc<AtomicU64>,
    waiting: Arc<Waiting>,
}

impl Stream for WatchedTerminal {
    type Item = Vec<u8>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.bytes.poll_next_unpin(cx)
    }
}

impl Drop for WatchedTerminal {
    fn drop(&mut self) {
        if self.waiting.unwatch_if(&self.terminal, self.generation) {
            let id = RequestId(self.next.fetch_add(1, Ordering::Relaxed));
            let command = Command::Terminal(TerminalCommand::Unwatch {
                terminal: self.terminal.clone(),
            });
            let _ = self.outbox.send(Message::Command { id, command });
        }
    }
}

fn failed(message: &str) -> ClientError {
    ClientError::Failed {
        code: ErrorCode::Unavailable,
        message: message.to_owned(),
    }
}

fn welcome_from(input: &mut impl Read) -> Result<Welcome, ClientError> {
    let Ok(Some(Frame::Message(message))) = read_frame(input) else {
        return Err(failed(NO_WELCOME));
    };
    match *message {
        Message::Welcome(welcome) => Ok(welcome),
        Message::Refused { code, message } => Err(ClientError::Refused { code, message }),
        _ => Err(failed(NO_WELCOME)),
    }
}

fn write_all(output: impl Write, outbox: &Receiver<Message>) {
    let mut output = BufWriter::new(output);
    for message in outbox {
        let frame = Frame::Message(Box::new(message));
        if write_frame(&mut output, &frame).is_err() || output.flush().is_err() {
            return;
        }
    }
}

fn spawn(name: &str, work: impl FnOnce() + Send + 'static) -> Result<(), ClientError> {
    thread::Builder::new()
        .name(name.to_owned())
        .spawn(work)
        .map(drop)
        .map_err(|_| failed(NO_THREAD))
}

impl Runner {
    /// # Errors
    ///
    /// Fails when the runner refuses the client, answers with something else than a welcome,
    /// or the connection fails before it does.
    pub fn connect(
        input: impl Read + Send + 'static,
        output: impl Write + Send + 'static,
        hello: Hello,
    ) -> Result<Self, ClientError> {
        Self::connect_within(input, output, hello, CONNECT_LIMIT)
    }

    /// # Errors
    ///
    /// Fails as `connect` does, and when the runner does not welcome the client within `limit`.
    pub fn connect_within(
        input: impl Read + Send + 'static,
        output: impl Write + Send + 'static,
        hello: Hello,
        limit: Duration,
    ) -> Result<Self, ClientError> {
        let mut output = BufWriter::new(output);
        write_frame(
            &mut output,
            &Frame::Message(Box::new(Message::Hello(hello))),
        )
        .map_err(|_| failed(NO_WELCOME))?;
        output.flush().map_err(|_| failed(NO_WELCOME))?;
        let waiting = Arc::new(Waiting::default());
        let reading = Arc::clone(&waiting);
        let (welcomed, welcome) = sync_channel(1);
        spawn(READER_THREAD, move || {
            let mut input = BufReader::new(input);
            let greeted = welcome_from(&mut input);
            let go_on = greeted.is_ok();
            if welcomed.send(greeted).is_ok() && go_on {
                read_all(&mut input, &reading);
            }
        })?;
        let welcome = match welcome.recv_timeout(limit) {
            Ok(welcome) => welcome?,
            Err(RecvTimeoutError::Timeout) => return Err(failed(WELCOME_TOO_SLOW)),
            Err(RecvTimeoutError::Disconnected) => return Err(failed(NO_WELCOME)),
        };
        let (outbox, outgoing) = channel();
        spawn(WRITER_THREAD, move || write_all(output, &outgoing))?;
        let first = welcome.first_request.unwrap_or(FIRST_REQUEST);
        Ok(Self {
            outbox: Outlet::Direct(outbox),
            waiting,
            next: Arc::new(AtomicU64::new(first.0)),
            welcome,
        })
    }

    pub fn relay(&self, runner: CloudRunnerId) -> Answer<Self> {
        let relay = Arc::new(Waiting::default());
        let (welcomed, welcome) = oneshot::channel();
        relay.expect_welcome(welcomed);
        self.waiting.relay_to(runner, Arc::clone(&relay));
        let outbox = Outlet::Via {
            outbox: self.outbox.outbox().clone(),
            runner,
        };
        let hello = Message::Hello(Hello::new(&self.welcome.build));
        if !outbox.send(hello) {
            return futures::future::ready(Err(ClientError::Stopped)).boxed();
        }
        welcome
            .map(move |welcome| {
                let welcome = welcome.map_err(|_| ClientError::Stopped)??;
                let first = welcome.first_request.unwrap_or(FIRST_REQUEST);
                Ok(Self {
                    outbox,
                    waiting: relay,
                    next: Arc::new(AtomicU64::new(first.0)),
                    welcome,
                })
            })
            .boxed()
    }

    #[must_use]
    pub const fn welcome(&self) -> &Welcome {
        &self.welcome
    }

    fn ask<T: Send + 'static>(
        &self,
        id: RequestId,
        awaiting: Awaiting,
        message: Message,
        answer: oneshot::Receiver<Result<T, Reply>>,
    ) -> Answer<T> {
        self.waiting.wait(id, awaiting);
        if !self.outbox.send(message) {
            self.waiting.forget(id);
        }
        answer
            .map(|answer| match answer {
                Ok(Ok(answer)) => Ok(answer),
                Ok(Err(reply)) => Err(ClientError::from(reply)),
                Err(oneshot::Canceled) => Err(ClientError::Stopped),
            })
            .boxed()
    }

    pub fn take_delegations(&self) -> DelegatedFeed {
        let (sender, delegated) = mpsc::unbounded();
        self.waiting.delegate_to(sender);
        if !self.outbox.send(Message::TakeDelegations) {
            tracing::debug!("the runner connection closed before taking delegations");
        }
        delegated.boxed()
    }

    pub fn pairing(&self, command: PairingCommand) -> Answer<PairingAnswer> {
        let id = self.next_request();
        let (sender, answer) = oneshot::channel();
        let message = Message::Pairing { id, command };
        self.ask(id, Awaiting::Pairing(sender), message, answer)
    }
}

impl RuntimeClient for Runner {
    fn hello(&self, _hello: Hello) -> Answer<Welcome> {
        futures::future::ready(Ok(self.welcome.clone())).boxed()
    }

    fn next_request(&self) -> RequestId {
        RequestId(self.next.fetch_add(1, Ordering::Relaxed))
    }

    fn send_as(&self, id: RequestId, command: Command) -> Answer<Reply> {
        let (sender, answer) = oneshot::channel();
        let message = Message::Command { id, command };
        self.ask(id, Awaiting::Reply(sender), message, answer)
    }

    fn ask_as(&self, id: RequestId, command: Command) -> Answer<ProtocolAnswer> {
        let (sender, answer) = oneshot::channel();
        let message = Message::Command { id, command };
        self.waiting.wait(id, Awaiting::Query(sender));
        if !self.outbox.send(message) {
            self.waiting.forget(id);
        }
        answer
            .map(|answer| match answer {
                Ok(Ok(answer)) => Ok(answer),
                Ok(Err(error)) => Err(error),
                Err(oneshot::Canceled) => Err(ClientError::Stopped),
            })
            .boxed()
    }

    fn subscribe(&self, since: Option<Seq>) -> Feeds {
        let (sink, feeds) = feed_queue();
        self.waiting.follow(sink);
        if !self.outbox.send(Message::Subscribe { since }) {
            self.waiting.stop_following();
        }
        feeds.boxed()
    }

    fn watch_terminal(&self, terminal: AgentRef) -> (Answer<Reply>, TerminalBytesFeed) {
        let (sink, bytes) = mpsc::unbounded();
        let generation = self.waiting.watch(terminal.clone(), sink);
        let feed = WatchedTerminal {
            terminal: terminal.clone(),
            generation,
            bytes,
            outbox: self.outbox.clone(),
            next: Arc::clone(&self.next),
            waiting: Arc::clone(&self.waiting),
        };
        let watch = Command::Terminal(TerminalCommand::Watch { terminal });
        (self.send(watch), feed.boxed())
    }

    fn snapshot(&self, scope: Scope) -> Answer<Snapshot> {
        let id = self.next_request();
        let (sender, answer) = oneshot::channel();
        let message = Message::AskSnapshot { id, scope };
        self.ask(id, Awaiting::Snapshot(sender), message, answer)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;
    use std::time::Instant;

    const BUILD: &str = "0.0.0";
    const SHORT: Duration = Duration::from_millis(50);

    #[test]
    fn a_runner_that_never_welcomes_the_client_is_given_up_on() -> std::io::Result<()> {
        let (ours, theirs) = UnixStream::pair()?;
        let started = Instant::now();
        let connected = Runner::connect_within(ours.try_clone()?, ours, Hello::new(BUILD), SHORT);
        assert!(matches!(
            connected,
            Err(ClientError::Failed {
                code: ErrorCode::Unavailable,
                ..
            })
        ));
        assert!(started.elapsed() < CONNECT_LIMIT);
        drop(theirs);
        Ok(())
    }
}
