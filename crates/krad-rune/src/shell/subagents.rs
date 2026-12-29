mod beside;
mod draft;

use self::beside::Beside;
use super::Model;
use crate::{
    features::{
        chat::{self, suggest::Offers, Messages},
        subagents::{self, Opened, Subagent},
    },
    ui::Load,
    Page,
};
use krad_domain::{ChatMessage, TerminalId};
use krad_protocol::{AgentRef, Answer, ChatCommand, Command, HistoryPart};
use rune::{El, Tx};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};

const TICK: Duration = Duration::from_secs(1);
const LOADING: &str = "Loading conversation…";
const NO_MESSAGES: &str = "No messages yet";
const NO_HISTORY: &str = "Its conversation was not kept.";

type History = Arc<[Arc<ChatMessage>]>;

#[derive(Default)]
pub(crate) struct Panel {
    open: Option<AgentRef>,
    beside: Beside,
    parked: HashMap<AgentRef, Beside>,
    saved: Load<History>,
    ticked: Option<Instant>,
    watch: Watch,
}

#[derive(Default)]
struct Watch {
    lead: Option<AgentRef>,
    seen: HashSet<AgentRef>,
    offered: Option<AgentRef>,
    declined: bool,
}

impl Watch {
    fn started(&mut self, lead: &AgentRef, agents: &[Subagent]) -> Option<AgentRef> {
        let is_known = self.lead.as_ref() == Some(lead);
        if !is_known {
            *self = Self {
                lead: Some(lead.clone()),
                ..Self::default()
            };
        }
        let mut fresh = None;
        for agent in agents {
            if self.seen.insert(agent.chat.clone()) && is_known && agent.session.is_some() {
                fresh = Some(agent.chat.clone());
            }
        }
        fresh
    }
}

fn folded(part: HistoryPart) -> History {
    let (HistoryPart::Whole { entries } | HistoryPart::Appended { entries, .. }) = part;
    let mut messages = Vec::new();
    for entry in &entries {
        krad_domain::fold_entry(&mut messages, entry);
    }
    if let Some(last) = messages.last_mut() {
        last.running = false;
    }
    messages.into_iter().map(Arc::new).collect()
}

impl Model {
    fn opened_subagent(&self) -> Option<&Subagent> {
        let open = self.subagents.open.as_ref()?;
        self.bridge
            .subagents()
            .iter()
            .find(|agent| agent.chat == *open)
    }

    pub(crate) fn open_reported(&mut self, worker: TerminalId, ran_on: &str) {
        let found = |is_there: &dyn Fn(Option<&str>) -> bool| {
            self.bridge
                .subagents()
                .iter()
                .find(|agent| agent.chat.terminal == worker && is_there(agent.place.as_deref()))
                .map(|agent| agent.chat.clone())
        };
        let chat = found(&|place| place.is_some_and(|place| ran_on.ends_with(place)))
            .or_else(|| found(&|place| place.is_none()));
        if let Some(chat) = chat {
            self.open_subagent(&chat);
        }
    }

    pub(crate) fn open_subagent(&mut self, chat: &AgentRef) -> bool {
        let is_known = self
            .bridge
            .subagents()
            .iter()
            .any(|agent| agent.chat == *chat);
        if !is_known {
            return false;
        }
        if self.subagents.open.as_ref() != Some(chat) {
            self.turn_panel_to(Some(chat.clone()));
        }
        self.detail.show_agents();
        true
    }

    fn turn_panel_to(&mut self, open: Option<AgentRef>) {
        let Panel {
            open: left,
            mut beside,
            mut parked,
            watch,
            ..
        } = std::mem::take(&mut *self.subagents);
        let agents = self.bridge.subagents();
        parked.retain(|chat, kept| {
            !kept.chat.draft_text().is_empty() || agents.iter().any(|agent| agent.chat == *chat)
        });
        if let Some(left) = left {
            beside.park();
            parked.insert(left, beside);
        }
        let mut beside = open
            .as_ref()
            .and_then(|chat| parked.remove(chat))
            .unwrap_or_default();
        beside.chat.reset_timeline();
        *self.subagents = Panel {
            open,
            beside,
            parked,
            watch,
            ..Panel::default()
        };
    }

    fn restore_refused_tells(&mut self) -> bool {
        self.subagents.beside.follow_edits();
        let refused = self.bridge.take_refused_tells();
        let is_restored = !refused.is_empty();
        for tell in refused {
            let beside = if self.subagents.open.as_ref() == Some(&tell.chat) {
                &mut self.subagents.beside
            } else {
                self.subagents.parked.entry(tell.chat).or_default()
            };
            beside.give_back(&tell.text, &tell.pictures);
        }
        is_restored
    }

    pub(crate) fn close_subagent(&mut self) {
        self.turn_panel_to(None);
    }

    fn follow_new_subagents(&mut self, lead: &AgentRef) -> bool {
        let agents_open = self.detail.agents_open();
        let watch = &mut self.subagents.watch;
        let fresh = watch.started(lead, self.bridge.subagents());
        if watch.offered.is_some() && !agents_open {
            watch.offered = None;
            watch.declined = true;
        }
        let Some(fresh) = fresh else {
            return false;
        };
        if self.page != Page::Session || watch.declined || self.opened_subagent().is_some() {
            return true;
        }
        if self.detail.offer_agents() {
            self.turn_panel_to(Some(fresh.clone()));
            self.subagents.watch.offered = Some(fresh);
        }
        true
    }

    pub(crate) fn subagent_chat(&self) -> &chat::Model {
        &self.subagents.beside.chat
    }

    pub(crate) fn subagent_chat_mut(&mut self) -> &mut chat::Model {
        &mut self.subagents.beside.chat
    }

    pub(crate) fn asked_chat(&mut self, chat: &AgentRef) -> &mut chat::Model {
        if self.subagents.open.as_ref() == Some(chat) && self.chat_key().as_ref() != Some(chat) {
            &mut self.subagents.beside.chat
        } else {
            &mut self.chat
        }
    }

    pub(crate) fn subagent_shown(&self) -> bool {
        self.page == Page::Session && self.detail.agents_open() && self.opened_subagent().is_some()
    }

    pub(crate) fn send_to_subagent(&mut self, text: String) -> bool {
        let Some(agent) = self
            .opened_subagent()
            .filter(|agent| agent.session.is_some())
        else {
            return false;
        };
        let chat = agent.chat.clone();
        let harness = self
            .bridge
            .live_beside(&chat)
            .map(|live| live.state.harness);
        let model = self.subagent_chat();
        let pictures = model.pictures();
        let text = model.skill_message(harness, &self.skill_settings(), text);
        self.bridge.tell_subagent(&chat, text.trim(), &pictures)
    }

    pub(crate) fn stop_subagent(&mut self) {
        let Some(chat) = self.opened_subagent().map(|agent| agent.chat.clone()) else {
            return;
        };
        self.bridge.stop_subagent(chat);
    }

    pub(super) fn subagents_panel(&self, width: f32, reduced: bool) -> El {
        let now = SystemTime::now();
        let Some(agent) = self.opened_subagent() else {
            return subagents::list(self.bridge.subagents(), now);
        };
        let messages = match (self.bridge.neighbor(&agent.chat), &self.subagents.saved) {
            (Ok(live), saved) if live.len() > 0 || !matches!(saved, Load::Ready(_)) => Ok(live),
            (_, Load::Ready(history)) => Ok(Messages::Saved(Arc::clone(history), 0)),
            (_, Load::Failed(problem)) => Err(problem.as_str()),
            _ if agent.is_live || agent.history.is_some() => Err(LOADING),
            _ if agent.session.is_none() => Err(NO_HISTORY),
            _ => Err(NO_MESSAGES),
        };
        subagents::view(&Opened {
            agent,
            messages,
            bridge: &self.bridge,
            chat: self.subagent_chat(),
            width,
            reduced,
            now,
        })
    }

    fn poll_subagent_chat(&mut self, chat: &AgentRef, tx: &mut Tx) -> bool {
        let beside = &mut self.subagents.beside;
        let changed = self
            .bridge
            .poll_beside(&mut beside.chat, chat, beside.shown.as_ref())
            | beside.chat.advance_text(tx)
            | beside.chat.expire_copy(Instant::now());
        beside.shown = self.bridge.live_beside(chat).cloned();
        let offers = Offers {
            place: self
                .opened_subagent()
                .filter(|agent| agent.place.is_none())
                .and_then(|_| self.suggest_place()),
            harness: self
                .subagents
                .beside
                .shown
                .as_ref()
                .map(|live| live.state.harness),
            commands: &[],
            settings: self.skill_settings(),
        };
        let shown = self.subagents.beside.shown.clone();
        let offers = Offers {
            commands: shown.as_ref().map_or(&[], |live| &live.state.commands),
            ..offers
        };
        self.subagents
            .beside
            .chat
            .poll_suggest(&offers, &self.bridge, tx)
            | changed
    }

    pub(super) fn poll_subagents(&mut self, tx: &mut Tx) -> bool {
        let lead = self.bridge.subagents_lead().cloned();
        let followed = self.restore_refused_tells()
            | lead.is_some_and(|lead| self.follow_new_subagents(&lead))
            | self.tick_subagents(tx);
        if !self.detail.agents_open() {
            return followed;
        }
        let mut changed = followed | self.subagents.saved.poll(tx);
        if let Some(agent) = self.opened_subagent() {
            let is_live = agent.is_live;
            let (chat, history) = (agent.chat.clone(), agent.history.clone());
            if self.page == Page::Session {
                self.bridge.keep_neighbor(&chat, tx);
            }
            changed |= self.poll_subagent_chat(&chat, tx);
            if !is_live
                && matches!(self.subagents.saved, Load::Idle)
                && self.bridge.neighbor(&chat).is_err()
            {
                if let Some(ask) = history {
                    self.subagents.saved = self.bridge.ask(
                        Command::Chat(ChatCommand::History {
                            environment: chat.environment.clone(),
                            ask,
                        }),
                        |answer| match answer {
                            Answer::History(part) => Some(folded(*part)),
                            _ => None,
                        },
                    );
                    changed = true;
                }
            }
        }
        changed
    }

    fn tick_subagents(&mut self, tx: &mut Tx) -> bool {
        if !self.bridge.subagents().iter().any(Subagent::is_running) {
            self.subagents.ticked = None;
            return false;
        }
        let now = Instant::now();
        if self
            .subagents
            .ticked
            .is_some_and(|last| now.duration_since(last) < TICK)
        {
            return false;
        }
        self.subagents.ticked = Some(now);
        tx.wake_after(TICK);
        true
    }
}

#[cfg(test)]
mod tests;
