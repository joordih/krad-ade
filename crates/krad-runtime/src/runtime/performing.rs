use futures::channel::oneshot;
use krad_agents::{ErrorCode, Incoming, Request, Response};
use krad_domain::{AppCommandInfo, PerformOutcome};
use krad_protocol::{ClientCommand, EventKind, PerformId, PerformRequested, Reply};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::{refused, Runtime, UNSUPPORTED_COMMAND};

const PERFORM_WAIT: Duration = Duration::from_secs(10);
const NO_SUCH_COMMAND: &str = "no connected window offers that app command";
const NO_WINDOW: &str = "no window with focus ran the app command";
const NOT_KNOWN: &str = "the window does not know that app command";
const NO_SUCH_CALL: &str = "no app command is waiting under that call";

#[derive(Debug)]
struct Waiting {
    command: String,
    reply: oneshot::Sender<Response>,
    deadline: Instant,
}

#[derive(Debug, Default)]
pub(crate) struct Performing {
    offered: Vec<AppCommandInfo>,
    waiting: BTreeMap<PerformId, Waiting>,
    last: PerformId,
}

fn reply_with(reply: oneshot::Sender<Response>, response: Response) {
    if reply.send(response).is_err() {
        tracing::trace!("an app command's caller left before its answer");
    }
}

impl Performing {
    pub(crate) fn tick(&mut self, now: Instant) {
        let due: Vec<PerformId> = self
            .waiting
            .iter()
            .filter(|(_, waiting)| waiting.deadline <= now)
            .map(|(call, _)| *call)
            .collect();
        for call in due {
            if let Some(waiting) = self.waiting.remove(&call) {
                reply_with(
                    waiting.reply,
                    Response::error(ErrorCode::Unavailable, NO_WINDOW),
                );
            }
        }
    }
}

impl Runtime {
    pub(super) fn execute_client(&mut self, command: ClientCommand) -> Reply {
        match command {
            ClientCommand::Declare { commands } => {
                self.performing.offered = commands;
                Reply::Accepted
            }
            ClientCommand::Performed { call, outcome } => {
                let Some(waiting) = self.performing.waiting.remove(&call) else {
                    return refused(krad_protocol::ErrorCode::NotFound, NO_SUCH_CALL);
                };
                let response = match outcome {
                    PerformOutcome::Done => Response::Performed {
                        command: waiting.command,
                    },
                    PerformOutcome::UnknownCommand | PerformOutcome::Unknown => {
                        Response::error(ErrorCode::NotFound, NOT_KNOWN)
                    }
                };
                reply_with(waiting.reply, response);
                Reply::Accepted
            }
            ClientCommand::Unknown => {
                refused(krad_protocol::ErrorCode::Unsupported, UNSUPPORTED_COMMAND)
            }
        }
    }

    pub(super) fn answer_app_commands(&mut self, incoming: Incoming) -> Option<Incoming> {
        match incoming.request {
            Request::AppCommands => {
                reply_with(
                    incoming.reply,
                    Response::AppCommands(self.performing.offered.clone()),
                );
                None
            }
            Request::Do { command, origin } => {
                if !self
                    .performing
                    .offered
                    .iter()
                    .any(|offered| offered.id == command)
                {
                    reply_with(
                        incoming.reply,
                        Response::error(ErrorCode::NotFound, NO_SUCH_COMMAND),
                    );
                    return None;
                }
                self.performing.last = PerformId(self.performing.last.0 + 1);
                let call = self.performing.last;
                self.outbox
                    .push(EventKind::PerformRequested(PerformRequested {
                        call,
                        command: command.clone(),
                        origin,
                    }));
                self.performing.waiting.insert(
                    call,
                    Waiting {
                        command,
                        reply: incoming.reply,
                        deadline: self.clock.instant() + PERFORM_WAIT,
                    },
                );
                None
            }
            _ => Some(incoming),
        }
    }
}
