#[cfg(test)]
use super::super::Update;
use super::super::{Bridge, Request};
use crate::features::{
    chat::{SubagentAsk, WorkerKind},
    subagents::Subagent,
};
use krad_domain::ChatImage;
use krad_protocol::{AgentRef, ChatAsk, ChatCommand};
use std::collections::VecDeque;

#[derive(Default)]
pub(in crate::runtime::bridge) struct Tells {
    waiting: VecDeque<Tell>,
    refused: Vec<Tell>,
}

pub(in crate::runtime::bridge) struct Said {
    pub(in crate::runtime::bridge) text: String,
    pub(in crate::runtime::bridge) images: Vec<ChatImage>,
}

pub(crate) struct Tell {
    pub(crate) chat: AgentRef,
    pub(crate) text: String,
    pub(crate) pictures: Vec<String>,
}

impl Tells {
    fn settle(&mut self, chat: &AgentRef) -> Option<Tell> {
        let first = self.waiting.iter().position(|told| told.chat == *chat)?;
        self.waiting.remove(first)
    }

    pub(in crate::runtime::bridge) fn interrupted(&mut self) {
        self.refused.extend(self.waiting.drain(..));
    }
}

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

    pub(crate) fn asks_beside(&self, chat: &AgentRef) -> Vec<ChatAsk> {
        self.inbox
            .asks
            .iter()
            .filter(|ask| ask.chat == *chat)
            .cloned()
            .collect()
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

    pub(crate) fn tell_subagent(
        &mut self,
        chat: &AgentRef,
        text: &str,
        pictures: &[String],
    ) -> bool {
        let Some(images) = self.images_to_send(chat, pictures) else {
            return false;
        };
        self.errors.remove(chat);
        let said = Said {
            text: text.to_owned(),
            images,
        };
        let is_sent = self
            .link
            .as_ref()
            .is_some_and(|link| link.send.send(Request::Tell(chat.clone(), said)).is_ok());
        if is_sent {
            self.tells.waiting.push_back(Tell {
                chat: chat.clone(),
                text: text.to_owned(),
                pictures: pictures.to_vec(),
            });
        }
        is_sent
    }

    pub(in crate::runtime::bridge) fn told(&mut self, chat: &AgentRef, result: Result<(), String>) {
        let tell = self.tells.settle(chat);
        if let Err(error) = result {
            self.errors.insert(chat.clone(), error);
            self.tells.refused.extend(tell);
        } else if let Some(tell) = tell {
            self.forget_images(chat, &tell.pictures);
        }
    }

    pub(crate) fn take_refused_tells(&mut self) -> Vec<Tell> {
        std::mem::take(&mut self.tells.refused)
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
                Request::Tell(chat, said) => Some((chat.terminal, said.text)),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn configured(&self) -> Vec<ChatCommand> {
        self.0
            .try_iter()
            .filter_map(|request| match request {
                Request::Configure(_, command) => Some(*command),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn pictures(&self) -> Vec<String> {
        self.0
            .try_iter()
            .filter_map(|request| match request {
                Request::Tell(_, said) => Some(said.images),
                _ => None,
            })
            .flatten()
            .map(|image| image.path.to_string_lossy().into_owned())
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

    pub(crate) fn attach_beside(&mut self, chat: &AgentRef, path: &str) {
        self.images_supported = true;
        let image = krad_domain::ChatImage {
            path: path.into(),
            format: krad_domain::ImageFormat::Png,
        };
        let offer = crate::features::chat::Offer::File(path.into());
        self.offer_images(
            vec![offer],
            0,
            (chat, crate::features::chat::Seat::Subagent),
        );
        self.apply(
            &mut crate::features::chat::Model::default(),
            Update::ImageAttached(chat.clone(), image),
        );
    }

    pub(crate) fn acknowledge(&mut self, chat: &AgentRef, result: Result<(), String>) {
        let mut model = crate::features::chat::Model::default();
        self.apply(&mut model, Update::Told(chat.clone(), result));
    }

    pub(crate) fn fail_command(&mut self, chat: &AgentRef, error: &str) {
        let mut model = crate::features::chat::Model::default();
        self.apply(
            &mut model,
            Update::CommandFinished(chat.clone(), Err(error.to_owned())),
        );
    }

    pub(crate) fn lose_runtime(&mut self) {
        self.enter_read_only(
            &mut crate::features::chat::Model::default(),
            "Runtime disconnected".into(),
        );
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
