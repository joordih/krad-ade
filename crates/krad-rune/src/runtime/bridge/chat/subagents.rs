use super::super::{Bridge, Request};
use crate::features::{
    chat::{SubagentAsk, WorkerKind},
    subagents::Subagent,
};
use krad_protocol::{AgentRef, ChatAsk, ChatCommand};

impl Bridge {
    pub(crate) fn subagents_lead(&self) -> Option<&AgentRef> {
        self.composer.lead()
    }

    pub(crate) fn subagents(&self) -> &[Subagent] {
        &self.composer.subagents
    }

    pub(crate) fn asks_of(&self, chat: &AgentRef) -> Option<(&ChatAsk, usize)> {
        let mut asks = self.inbox.asks.iter().filter(|ask| ask.chat == *chat);
        let first = asks.next()?;
        Some((first, asks.count() + 1))
    }

    pub(crate) fn answer_subagent(&mut self, command: ChatCommand) -> bool {
        let ChatCommand::AnswerAsk { chat, .. } = &command else {
            return false;
        };
        self.composer
            .subagents
            .iter()
            .any(|agent| agent.chat == *chat)
            && self.answer_notice(command)
    }

    pub(crate) fn chat_problem(&self, chat: &AgentRef) -> Option<&str> {
        self.errors.get(chat).map(String::as_str)
    }

    pub(in crate::runtime::bridge) fn subagent_ask(&self) -> Option<SubagentAsk<'_>> {
        self.composer
            .subagents
            .iter()
            .filter(|agent| agent.kind == WorkerKind::Waiting)
            .filter(|agent| !self.neighbors.contains_key(&agent.chat))
            .find_map(|agent| {
                let (request, count) = self.asks_of(&agent.chat)?;
                Some(SubagentAsk {
                    request,
                    count,
                    name: &agent.name,
                    problem: self.chat_problem(&agent.chat),
                })
            })
    }

    pub(crate) fn tell_subagent(&mut self, chat: &AgentRef, text: &str) -> bool {
        self.errors.remove(chat);
        self.link.as_ref().is_some_and(|link| {
            link.send
                .send(Request::Send(chat.clone(), text.to_owned()))
                .is_ok()
        })
    }

    pub(crate) fn stop_subagent(&self, chat: AgentRef) {
        if let Some(link) = &self.link {
            link.send.send(Request::Interrupt(chat)).unwrap_or_default();
        }
    }
}

#[cfg(debug_assertions)]
impl Bridge {
    pub(crate) fn snapshot_subagents(&mut self, agents: Vec<Subagent>, asks: Vec<ChatAsk>) {
        self.composer.workers = agents.iter().filter_map(Subagent::open).collect();
        self.composer.subagents = agents;
        self.inbox.asks = asks;
    }

    pub(crate) fn snapshot_neighbor(&mut self, chat: crate::runtime::chat::feed::SharedChat) {
        self.neighbors.entry(chat.tail.chat.clone()).or_default();
        self.update_neighbor(chat);
    }
}

#[cfg(test)]
pub(crate) struct Told(std::sync::mpsc::Receiver<Request>);

#[cfg(test)]
impl Told {
    pub(crate) fn messages(&self) -> Vec<(krad_domain::TerminalId, String)> {
        self.0
            .try_iter()
            .filter_map(|request| match request {
                Request::Send(chat, text) => Some((chat.terminal, text)),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn give_history(&self, part: &krad_protocol::HistoryPart) -> bool {
        self.0.try_iter().any(|request| match request {
            Request::Ask(ask) => {
                (ask.deliver)(Ok(krad_protocol::Answer::History(Box::new(part.clone()))));
                true
            }
            _ => false,
        })
    }

    pub(crate) fn stopped(&self) -> Vec<krad_domain::TerminalId> {
        self.0
            .try_iter()
            .filter_map(|request| match request {
                Request::Interrupt(chat) => Some(chat.terminal),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn answered(&self) -> Vec<krad_domain::TerminalId> {
        self.0
            .try_iter()
            .filter_map(|request| match request {
                Request::Answer(chat, ..) => Some(chat.terminal),
                _ => None,
            })
            .collect()
    }
}

#[cfg(test)]
impl Bridge {
    pub(crate) fn replace_subagents(&mut self, agents: Vec<Subagent>) {
        self.inbox.asks.retain(|ask| {
            agents
                .iter()
                .any(|agent| agent.chat == ask.chat && agent.kind == WorkerKind::Waiting)
        });
        self.composer.subagents = agents;
    }

    pub(crate) fn listen(&mut self) -> Told {
        let (send, input) = std::sync::mpsc::channel();
        let (_, receive) = std::sync::mpsc::channel();
        self.link = Some(super::super::Link {
            send,
            receive,
            worker: None,
        });
        Told(input)
    }
}
