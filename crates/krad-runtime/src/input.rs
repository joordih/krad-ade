use futures::channel::{mpsc, oneshot};
use krad_agents::{Incoming, Response};
use krad_domain::{CloudRunnerId, EnvironmentName, Settings};
use krad_host::MachineChannel;
use krad_protocol::{
    AgentRef, Command, DelegationId, Feed, Reply, RequestId, Scope, Seq, Snapshot, WebhookTest,
};
use krad_session::AnsiPalette;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;

use crate::bus::Delegated;
use crate::chats::{ChatStart, OfferedBuffers};
use crate::cloud::runners::{RunnerLine, RunnerLineError};
use crate::harnesses::opencode::OpencodeInput;
use crate::jobs::JobDone;
use crate::kraddies::DigestReply;
use crate::runtime::AnswerSink;
use crate::terminals::{Shared, TerminalAction, TerminalLaunch, TerminalWatch, WatchId};

#[derive(Debug)]
pub(crate) enum RunnerInput {
    Connect {
        runner: CloudRunnerId,
        reply: oneshot::Sender<Result<RunnerLine, RunnerLineError>>,
    },
}

#[derive(Debug)]
pub(crate) enum Input {
    Command {
        id: RequestId,
        command: Command,
        reply: oneshot::Sender<Reply>,
        answered: AnswerSink,
    },
    Subscribe {
        feed: mpsc::Sender<Feed>,
        queued: Arc<AtomicUsize>,
        capacity: usize,
        since: Option<Seq>,
    },
    Snapshot {
        scope: Scope,
        reply: oneshot::Sender<Snapshot>,
    },
    Settings(oneshot::Sender<Settings>),
    Bus(Incoming),
    BusRespond {
        delegation: DelegationId,
        response: Response,
    },
    BusDropped(DelegationId),
    Delegate(mpsc::Sender<Delegated>),
    WebhookTested(WebhookTest),
    JobDone(JobDone),
    SettingsNotSaved(String),
    LayoutNotSaved(String),
    KraddieNotSaved(String),
    DigestHeard {
        chat: AgentRef,
        reply: DigestReply,
    },
    OpenTerminal {
        terminal: AgentRef,
        launch: TerminalLaunch,
        shared: Arc<Shared>,
    },
    TerminalAction {
        terminal: AgentRef,
        action: TerminalAction,
    },
    WatchTerminal {
        terminal: AgentRef,
        reply: oneshot::Sender<Option<TerminalWatch>>,
    },
    UnwatchTerminal {
        terminal: AgentRef,
        watch: WatchId,
    },
    TerminalPalette(AnsiPalette),
    Runner(RunnerInput),
    MachineChannel {
        environment: EnvironmentName,
        channel: Result<MachineChannel, String>,
    },
    ArchiveChange {
        id: RequestId,
        change: Box<crate::ArchiveChange>,
        reply: oneshot::Sender<Result<Box<krad_domain::EnvironmentData>, String>>,
    },
    Team {
        id: RequestId,
        request: Box<crate::TeamRequest>,
        reply: oneshot::Sender<Reply>,
    },
    Handoff {
        change: Box<crate::ChatHandoff>,
        reply: oneshot::Sender<Reply>,
    },
    OpenChat {
        chat: AgentRef,
        start: Box<ChatStart>,
    },
    OfferBuffers {
        environment: EnvironmentName,
        buffers: OfferedBuffers,
    },
    Opencode(OpencodeInput),
    Wake,
    Tick,
    Stop,
}
