use crate::agent::AgentPreset;
use crate::environment::EnvironmentData;
use crate::ids::{EnvironmentName, GroupId, ResumeId, SessionId, TerminalId};
use crate::model::{lenient_model, ChatChoice, ModelId};
use crate::usage::Spend;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum LeadOrigin {
    #[default]
    Chosen,
    Spawned,
}

impl LeadOrigin {
    #[must_use]
    pub fn is_chosen(&self) -> bool {
        *self == Self::Chosen
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SessionLead {
    pub preset: AgentPreset,
    #[serde(default, deserialize_with = "lenient_model")]
    pub model: Option<ModelId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub workers: Vec<Worker>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal: Option<TerminalId>,
    #[serde(default, skip_serializing_if = "LeadOrigin::is_chosen")]
    pub origin: LeadOrigin,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub away: Vec<AwayWorker>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AwayWorker {
    pub environment: EnvironmentName,
    pub terminal: TerminalId,
    pub task: String,
    #[serde(default)]
    pub owes_report: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub led_by: Option<TerminalId>,
}

impl AwayWorker {
    fn is(&self, environment: &EnvironmentName, terminal: TerminalId) -> bool {
        self.environment == *environment && self.terminal == terminal
    }
}

impl SessionLead {
    #[must_use]
    pub const fn new(preset: AgentPreset, model: Option<ModelId>) -> Self {
        Self {
            preset,
            model,
            workers: Vec::new(),
            terminal: None,
            origin: LeadOrigin::Chosen,
            away: Vec::new(),
        }
    }

    #[must_use]
    pub const fn spawned_by(terminal: TerminalId, preset: AgentPreset) -> Self {
        Self {
            preset,
            model: None,
            workers: Vec::new(),
            terminal: Some(terminal),
            origin: LeadOrigin::Spawned,
            away: Vec::new(),
        }
    }

    #[must_use]
    pub fn chats(&self) -> Vec<TerminalId> {
        let mut chats: Vec<TerminalId> = self.terminal.into_iter().collect();
        for chat in self.other_chats() {
            if !chats.contains(&chat) {
                chats.push(chat);
            }
        }
        chats
    }

    fn other_chats(&self) -> impl Iterator<Item = TerminalId> + '_ {
        let workers = self.workers.iter().filter_map(|worker| worker.led_by);
        workers.chain(self.away.iter().filter_map(|away| away.led_by))
    }

    #[must_use]
    pub fn is_led_by(&self, chat: TerminalId) -> bool {
        self.terminal == Some(chat) || self.other_chats().any(|other| other == chat)
    }

    #[must_use]
    pub fn chat_of(&self, led_by: Option<TerminalId>) -> Option<TerminalId> {
        led_by.or(self.terminal)
    }

    pub fn workers_of(&self, chat: TerminalId) -> impl Iterator<Item = &Worker> {
        self.workers
            .iter()
            .filter(move |worker| self.chat_of(worker.led_by) == Some(chat))
    }

    pub fn away_of(&self, chat: TerminalId) -> impl Iterator<Item = &AwayWorker> {
        self.away
            .iter()
            .filter(move |away| self.chat_of(away.led_by) == Some(chat))
    }

    fn without_chat(mut self, chat: TerminalId) -> Option<Self> {
        self.workers.retain(|worker| worker.led_by != Some(chat));
        self.away.retain(|away| away.led_by != Some(chat));
        if self.terminal != Some(chat) {
            return Some(self);
        }
        self.workers.retain(|worker| worker.led_by.is_some());
        self.away.retain(|away| away.led_by.is_some());
        let heir = self.other_chats().next()?;
        self.terminal = Some(heir);
        self.origin = LeadOrigin::Spawned;
        Some(self)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Worker {
    pub terminal: TerminalId,
    pub task: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<SessionId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reopen: Option<WorkerReopen>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reports_to: Option<TerminalId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub led_by: Option<TerminalId>,
    #[serde(default, skip_serializing_if = "Spend::is_empty")]
    pub spent: Spend,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WorkerReopen {
    pub harness: AgentPreset,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<GroupId>,
    pub resume: ResumeId,
    #[serde(default, skip_serializing_if = "ChatChoice::is_empty")]
    pub choice: ChatChoice,
}

impl EnvironmentData {
    #[must_use]
    pub fn lead(&self, id: SessionId) -> Option<&SessionLead> {
        self.session(id)?.lead.as_ref()
    }

    pub(super) fn lead_mut(&mut self, id: SessionId) -> Option<&mut SessionLead> {
        self.sessions
            .iter_mut()
            .find(|session| session.id == id)?
            .lead
            .as_mut()
    }

    pub(super) fn leads(&self) -> impl Iterator<Item = &SessionLead> {
        let open = self.sessions.iter().map(|session| &session.lead);
        let archived = self.archive.sessions.iter().map(|session| &session.lead);
        open.chain(archived).flatten()
    }

    pub(crate) fn drop_lost_reopens(&mut self) {
        let known: Vec<GroupId> = self.groups.iter().map(|group| group.id).collect();
        let closed = self.archive.projects.iter().map(|project| project.group);
        let kept: Vec<GroupId> = known.iter().copied().chain(closed).collect();
        let open = self.sessions.iter_mut().map(|session| &mut session.lead);
        let archived = self
            .archive
            .sessions
            .iter_mut()
            .map(|session| &mut session.lead);
        for (leads, groups) in [
            (open.flatten().collect::<Vec<_>>(), &known),
            (archived.flatten().collect(), &kept),
        ] {
            for worker in leads.into_iter().flat_map(|lead| &mut lead.workers) {
                worker
                    .reopen
                    .take_if(|reopen| reopen.group.is_some_and(|group| !groups.contains(&group)));
            }
        }
    }

    pub fn dismiss_lead(&mut self, id: SessionId) -> Option<SessionLead> {
        self.sessions
            .iter_mut()
            .find(|session| session.id == id)
            .and_then(|session| session.lead.take())
    }

    #[must_use]
    pub fn session_led_by(&self, terminal: TerminalId) -> Option<SessionId> {
        self.sessions
            .iter()
            .find(|session| {
                session
                    .lead
                    .as_ref()
                    .is_some_and(|lead| lead.is_led_by(terminal))
            })
            .map(|session| session.id)
    }

    #[must_use]
    pub fn session_to_lead(&self, chat: TerminalId) -> Option<SessionId> {
        self.session_led_by(chat).or_else(|| {
            let session = self.session_of(chat)?;
            self.lead(session).map(|_| session)
        })
    }

    #[must_use]
    pub fn away_worker(
        &self,
        environment: &EnvironmentName,
        terminal: TerminalId,
    ) -> Option<(TerminalId, &AwayWorker)> {
        self.sessions.iter().find_map(|session| {
            let lead = session.lead.as_ref()?;
            let away = lead
                .away
                .iter()
                .find(|away| away.is(environment, terminal))?;
            Some((lead.chat_of(away.led_by)?, away))
        })
    }

    pub(crate) fn note_away(&mut self, session: SessionId, worker: AwayWorker) -> bool {
        let Some(lead) = self.lead_mut(session) else {
            return false;
        };
        let known = lead
            .away
            .iter_mut()
            .find(|away| away.is(&worker.environment, worker.terminal));
        match known {
            Some(known) => *known = worker,
            None => lead.away.push(worker),
        }
        true
    }

    pub(crate) fn forget_away(
        &mut self,
        session: SessionId,
        environment: &EnvironmentName,
        terminal: TerminalId,
    ) -> bool {
        let Some(lead) = self.lead_mut(session) else {
            return false;
        };
        let known = lead.away.len();
        lead.away.retain(|away| !away.is(environment, terminal));
        lead.away.len() != known
    }

    pub(crate) fn drop_worker(&mut self, terminal: TerminalId) {
        for session in &mut self.sessions {
            session.lead = session
                .lead
                .take()
                .and_then(|lead| lead.without_chat(terminal));
            let workers = session.lead.iter_mut().flat_map(|lead| &mut lead.workers);
            for worker in workers.filter(|worker| worker.terminal == terminal) {
                worker.session = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environment::seed_environment;
    use crate::group::WorkerSpawn;

    fn claude() -> SessionLead {
        SessionLead::new(AgentPreset::ClaudeCode, None)
    }

    fn led_session() -> (EnvironmentData, SessionId) {
        let mut environment = seed_environment();
        environment.enter_sessions();
        let id = environment
            .active_session
            .unwrap_or_else(|| unreachable!("Sessions mode opens a session"));
        if let Some(session) = environment
            .sessions
            .iter_mut()
            .find(|session| session.id == id)
        {
            session.lead = Some(claude());
        }
        (environment, id)
    }

    #[test]
    fn closing_a_workers_tab_keeps_it_as_closed() {
        let (mut environment, id) = led_session();
        let terminal = environment.nodes[0].id;
        let spawn = WorkerSpawn {
            lead: Some(id),
            led_by: None,
            task: "webhook".to_owned(),
        };
        environment.open_worker_session(terminal, spawn);
        environment.remove_terminal_tiles(terminal);
        let workers = environment.lead(id).map(|lead| lead.workers.clone());
        assert_eq!(
            workers,
            Some(vec![Worker {
                terminal,
                task: "webhook".to_owned(),
                session: None,
                reopen: None,
                reports_to: None,
                led_by: None,
                spent: Spend::default(),
            }])
        );
    }

    #[test]
    fn dismissing_a_lead_hands_back_its_workers() {
        let (mut environment, id) = led_session();
        let dismissed = environment.dismiss_lead(id);
        assert_eq!(dismissed, Some(claude()));
        assert_eq!(environment.lead(id), None);
    }
}
