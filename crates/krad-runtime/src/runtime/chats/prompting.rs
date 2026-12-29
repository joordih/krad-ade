use krad_agents::{Caller, Incoming, Request};
use krad_domain::{
    AttentionKind, AttentionTarget, EnvironmentName, PromptAsker, Sight, TerminalId,
};
use krad_protocol::{AttentionCommand, PromptCommand, Reply};

use crate::attention::prompted::{Channel, Destination};
use crate::runtime::{refused, AnswerSink, Runtime, UNSUPPORTED_COMMAND};
use krad_protocol::ErrorCode;

const NO_TERMINAL: &str = "only an agent in a terminal or chat of the app may ask the user";

impl Runtime {
    pub(in crate::runtime) fn execute_prompt(
        &mut self,
        command: PromptCommand,
        sink: AnswerSink,
    ) -> Reply {
        match command {
            PromptCommand::Raise { spec } => {
                let clients = self.subscriber_count;
                self.prompted.raise(
                    *spec,
                    Destination::Request(sink),
                    clients,
                    self.clock.instant(),
                    &mut self.outbox,
                );
                Reply::Accepted
            }
            PromptCommand::Answer { prompt, reply } => self.answer_prompt(prompt, reply),
            PromptCommand::AnswerSecret { prompt, reply } => {
                self.prompted
                    .answer(prompt, reply, Channel::Secret, &mut self.outbox)
            }
            PromptCommand::Cancel { prompt } => self.prompted.cancel(prompt, &mut self.outbox),
            PromptCommand::Unknown => refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND),
        }
    }

    pub(in crate::runtime) fn answer_prompt_requests(
        &mut self,
        incoming: Incoming,
    ) -> Option<Incoming> {
        let Request::Prompt(_) = &incoming.request else {
            return Some(incoming);
        };
        let Incoming {
            from,
            request: Request::Prompt(asked),
            reply,
        } = incoming
        else {
            return None;
        };
        let Caller::Terminal(terminal) = &from else {
            if reply
                .send(krad_agents::Response::error(
                    krad_agents::ErrorCode::Forbidden,
                    NO_TERMINAL,
                ))
                .is_err()
            {
                tracing::trace!("a prompt's asker left before its refusal");
            }
            return None;
        };
        let environment = EnvironmentName::new(terminal.environment.clone());
        let terminal = TerminalId(terminal.terminal);
        let spec = asked.asked_by(PromptAsker::Agent {
            environment: environment.clone(),
            terminal,
        });
        let clients = self.subscriber_count;
        self.prompted.raise(
            spec,
            Destination::Bus(reply),
            clients,
            self.clock.instant(),
            &mut self.outbox,
        );
        let target = AttentionTarget::new(environment, terminal);
        let title = self
            .environments
            .node_title(&krad_protocol::AgentRef {
                environment: target.environment.clone(),
                terminal,
            })
            .unwrap_or_default();
        let raise = AttentionCommand::Raise {
            target,
            kind: AttentionKind::Ask,
            sight: Sight::Unwatched,
            title,
        };
        self.attention.execute(&raise, &mut self.outbox);
        None
    }
}
