mod form;
use super::super::{Load, Menu, Model};
use crate::features::chat::TeamStatus;
use crate::{runtime::model_id::CustomRule, runtime::profile::Group};
pub(in crate::shell) use form::view;
use krad_domain::{AgentPreset, Effort, ModelId};
use krad_protocol::AgentRef;
use krad_runtime::{TeamEvent, TeamRequest, TeamRole};
use krad_store::TeamProfile;
use rune::{TextEdit, Tx};
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, Receiver, TryRecvError},
    Arc,
};
use std::time::Duration;

type Choice = (AgentPreset, Option<ModelId>);
const POLL: Duration = Duration::from_millis(100);
const LEADER_CHANGED: &str =
    "Select this profile’s leader in the chat first or use the current chat as leader.";
const AGENTS: [AgentPreset; 3] = [
    AgentPreset::ClaudeCode,
    AgentPreset::Codex,
    AgentPreset::Opencode,
];

struct Run {
    events: Receiver<TeamEvent>,
    cancel: Arc<AtomicBool>,
    status: &'static str,
}

#[derive(Default)]
pub(in crate::shell) struct Teams {
    runs: HashMap<AgentRef, Run>,
    workers: Vec<(AgentRef, Load<Group>)>,
    results: HashMap<AgentRef, &'static str>,
    profiles: Load<Vec<TeamProfile>>,
    save: Load<Vec<TeamProfile>>,
    owner: Option<AgentRef>,
    form: Option<Form>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Picker {
    Agent(usize),
    Model(usize),
    Effort(usize),
}

impl Picker {
    fn trigger(self) -> String {
        match self {
            Self::Agent(index) => format!("team-agent-{index}"),
            Self::Model(index) => format!("team-options-{index}"),
            Self::Effort(index) => format!("team-effort-{index}"),
        }
    }
}

struct Form {
    name: TextEdit,
    roles: [(AgentPreset, TextEdit); 4],
    efforts: [Option<Effort>; 4],
    list: Option<Picker>,
}

impl From<&TeamProfile> for Form {
    fn from(profile: &TeamProfile) -> Self {
        Self {
            name: TextEdit::new(&profile.name),
            roles: profile.roles.each_ref().map(|(agent, id)| {
                (
                    *agent,
                    TextEdit::new(id.as_ref().map_or("", ModelId::as_str)),
                )
            }),
            efforts: profile.efforts,
            list: None,
        }
    }
}

impl Form {
    fn profile(&self) -> Result<TeamProfile, &'static str> {
        let name = self.name.text.trim();
        if name.is_empty() || name.len() > 64 {
            return Err("Name the profile in up to 64 bytes.");
        }
        let mut roles = [const { (AgentPreset::ClaudeCode, None) }; 4];
        for (role, (agent, text)) in roles.iter_mut().zip(&self.roles) {
            let value = text.text.trim();
            let model = if value.is_empty() {
                None
            } else if let Some(rule) = CustomRule::for_harness(*agent) {
                Some(
                    rule.validate(value)
                        .map_err(crate::runtime::model_id::CustomProblem::message)?,
                )
            } else {
                Some(ModelId::parse(value).ok_or("Invalid model ID")?)
            };
            *role = (*agent, model);
        }
        Ok(TeamProfile {
            name: name.to_owned(),
            roles,
            efforts: self.efforts,
        })
    }
}

impl Model {
    pub(crate) fn open_team(&mut self) {
        let Some(key) = self.chat_key() else { return };
        let Some(current) = self.bridge.current_model(&key) else {
            return;
        };
        if matches!(self.teams.save, Load::Pending(_)) {
            return;
        }
        let fallback = TeamProfile {
            name: "My team".into(),
            efforts: [None; 4],
            roles: [
                current,
                (AGENTS[0], None),
                (AGENTS[1], None),
                (AGENTS[0], None),
            ],
        };
        let profile = self.chat.team.as_ref().unwrap_or(&fallback);
        self.teams.form = Some(Form::from(profile));
        self.teams.owner = Some(key);
        self.teams.save = Load::Idle;
        if let Some(dir) = self.bridge.profile_dir.clone() {
            self.teams
                .profiles
                .start(move || krad_store::read_teams(&dir).map_err(|e| e.to_string()));
        }
        self.menu = Menu::Team;
    }

    pub(in crate::shell) fn dismiss_team(&mut self, tx: &mut Tx) {
        if let Some(picker) = self.teams.form.as_mut().and_then(|form| form.list.take()) {
            tx.focus(picker.trigger(), true);
        } else {
            self.menu = Menu::Closed;
            tx.focus("chat-team", true);
        }
    }

    fn save_team(&mut self, profile: TeamProfile) {
        let (Some(dir), Load::Ready(original)) =
            (self.bridge.profile_dir.clone(), &self.teams.profiles)
        else {
            return;
        };
        if self.bridge.read_only() || matches!(self.teams.save, Load::Pending(_)) {
            return;
        }
        let previous = original.clone();
        self.teams.save.start(move || {
            krad_store::save_team(&dir, &previous, profile).map_err(|e| e.to_string())
        });
    }

    fn leader(&self) -> Option<Choice> {
        let key = self.chat_key()?;
        if Some(&key) != self.teams.owner.as_ref() {
            return None;
        }
        self.bridge.current_model(&key)
    }

    pub(in crate::shell) fn cancel_team(&self) -> bool {
        if let Some(run) = self.chat_key().and_then(|id| self.teams.runs.get(&id)) {
            run.cancel.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    pub(in crate::shell) fn submit_team(&mut self, text: String) -> bool {
        let (Some(chat), Some(profile)) = (self.chat_key(), self.chat.team.as_ref()) else {
            return false;
        };
        if self.teams.runs.contains_key(&chat) {
            return false;
        }
        self.teams.results.remove(&chat);
        if self.bridge.current_model(&chat).as_ref() != Some(&profile.roles[0]) {
            self.chat.team_status = Some(TeamStatus::Idle(LEADER_CHANGED));
            return false;
        }
        let (events, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let [leader, planner, coder, reviewer] = std::array::from_fn(|index| {
            let (agent, model) = &profile.roles[index];
            TeamRole {
                agent: *agent,
                model: model.clone(),
                effort: profile.efforts[index],
            }
        });
        let request = TeamRequest {
            chat: chat.clone(),
            leader,
            planner,
            coder,
            reviewer,
            task: text,
            events,
            cancel: Arc::clone(&cancel),
        };
        if !self.chat.pictures().is_empty() || !self.bridge.launch_team(request) {
            self.chat.team_status = Some(TeamStatus::Idle(
                "Teams take text only. Remove attachments and check the connection.",
            ));
            return false;
        }
        self.teams.runs.insert(
            chat,
            Run {
                events: rx,
                cancel,
                status: "Planning",
            },
        );
        true
    }

    pub(in crate::shell) fn poll_teams(&mut self, tx: &mut Tx) -> bool {
        let mut changed = self.teams.profiles.poll(tx);
        if self.teams.save.poll(tx) {
            if let Load::Ready(list) = &self.teams.save {
                self.teams.profiles = Load::Ready(list.clone());
            }
            changed = true;
        }
        if self.menu == Menu::Team {
            if self.teams.owner != self.chat_key() {
                self.menu = Menu::Closed;
                changed = true;
            }
            if let Some(form) = &self.teams.form {
                for (agent, _) in &form.roles {
                    self.bridge.request_models(*agent);
                }
            }
        }
        let teams = &mut self.teams;
        if !teams.runs.is_empty() {
            tx.wake_after(POLL);
        }
        teams.runs.retain(|chat, run| loop {
            let result = match run.events.try_recv() {
                Ok(TeamEvent::Worker(terminal)) => {
                    let worker = AgentRef {
                        environment: chat.environment.clone(),
                        terminal,
                    };
                    teams
                        .workers
                        .push((chat.clone(), self.bridge.team_worker(worker)));
                    run.status = match run.status {
                        "Planning" => "Leader + planner",
                        "Leader + planner" => "Coder",
                        _ => "Review & synthesis",
                    };
                    changed = true;
                    continue;
                }
                Ok(TeamEvent::Finished(result)) => result.err().unwrap_or("Team finished"),
                Err(TryRecvError::Disconnected) => "Team stopped",
                Err(TryRecvError::Empty) => return true,
            };
            teams.results.insert(chat.clone(), result);
            changed = true;
            return false;
        });
        teams.workers.retain_mut(|(chat, job)| {
            job.poll(tx);
            if matches!(job, Load::Pending(_)) {
                return true;
            }
            if let (Load::Ready(group), Load::Ready(profile)) = (job, &mut self.profile) {
                if let Some(project) = profile
                    .environments
                    .iter_mut()
                    .find(|e| e.id == chat.environment.as_str())
                    .and_then(|e| {
                        e.groups
                            .iter_mut()
                            .find(|g| g.root == group.root && g.id == group.id)
                    })
                {
                    for session in group.sessions.drain(..) {
                        if !project.sessions.iter().any(|s| s.id == session.id) {
                            project.sessions.push(session);
                            changed = true;
                        }
                    }
                }
            }
            false
        });
        if let Some(key) = self.chat_key() {
            let state = self
                .teams
                .runs
                .get(&key)
                .map(|run| TeamStatus::Working(run.status))
                .or_else(|| self.teams.results.get(&key).copied().map(TeamStatus::Idle));
            if let Some(status) = state.filter(|_| self.chat.team.is_some()) {
                if self.chat.team_status != Some(status) {
                    self.chat.team_status = Some(status);
                    changed = true;
                }
            }
        }
        changed
    }
}
