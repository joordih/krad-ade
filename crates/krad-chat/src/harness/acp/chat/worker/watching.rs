use agent_client_protocol_schema::v1::TerminalId;
use krad_domain::{ChatEvent, ToolOutput, ToolUseId};
use std::time::{Duration, Instant};

use super::Worker;
use crate::harness::acp::chat::output::terminal_output;
use crate::live::control::LiveEvent;

pub(super) const TERMINAL_REFRESH: Duration = Duration::from_millis(250);

#[derive(Debug)]
pub(super) struct Watched {
    tool: ToolUseId,
    terminal: TerminalId,
    shown: Option<ToolOutput>,
}

impl<S: FnMut(LiveEvent)> Worker<S> {
    pub(super) fn watch_new_terminals(&mut self) {
        let terminals = self.translator.take_terminals();
        self.watched
            .extend(terminals.into_iter().map(|(tool, terminal)| Watched {
                tool,
                terminal,
                shown: None,
            }));
    }

    pub(super) fn refresh_terminals(&mut self) {
        self.refreshed = Instant::now();
        let mut watched = std::mem::take(&mut self.watched);
        watched.retain_mut(|watched| {
            let Some(snapshot) = self.client_side.terminals.snapshot(&watched.terminal) else {
                return false;
            };
            let finished = snapshot.exit_status.is_some();
            let output = terminal_output(snapshot);
            if watched.shown.as_ref() != Some(&output) {
                watched.shown = Some(output.clone());
                (self.sink)(LiveEvent::Chat(ChatEvent::ToolOutput {
                    tool: watched.tool.clone(),
                    output,
                }));
            }
            !finished
        });
        watched.append(&mut self.watched);
        self.watched = watched;
    }
}
