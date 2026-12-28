use crate::features::chat::{effort, ModelChoice, WorkerInfo};
use crate::features::subagents::Subagent;
use crate::runtime::chat::feed::SharedChat;
use futures::{FutureExt, StreamExt as _};
use krad_client::{Feeds, InProcess, RuntimeClient};
use krad_domain::{
    snap_effort, AcpAgentId, AcpEffort, AgentPreset, Effort, EffortSnap, EnvironmentData,
    EnvironmentName, GroupGit, Host, ModelId, ModelOffer, ModelSource, ResumeId,
};
use krad_protocol::{
    AgentRef, ChatAskId, ChatState, Command, EventKind, Feed, HarnessSpot, HostCommand,
    ListedModels, ModelsCommand, Reply, Snapshot,
};
use krad_runtime::{CloseMode, WaitError};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{
        mpsc::{Receiver, RecvTimeoutError},
        Arc,
    },
    time::Duration,
};

pub(super) mod asks;
mod git;
mod models;
use models as listing;
mod ssh;
pub(super) use ssh::connect;
mod team;
pub(super) mod usage;

pub(super) use listing::Key;
pub(crate) use listing::ModelListing;
use listing::{Asked, Listings};

const BATCH: usize = 512;
const PACE: Duration = Duration::from_millis(250);
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
const DETECT_PACE: Duration = Duration::from_secs(15);
const UNCONFIRMED: &str = "The runtime did not confirm the model listing.";
const FREE: &str = "Free";

type LedSession = (EnvironmentName, krad_domain::SessionId, CloseMode);

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Catalog {
    ssh: HashMap<EnvironmentName, krad_protocol::HostState>,
    listed: Vec<ListedModels>,
    hosts: HashMap<EnvironmentName, Host>,
    subagents: HashMap<AgentRef, Vec<Subagent>>,
    worker_sessions: HashMap<String, HashSet<krad_domain::SessionId>>,
    nests: HashMap<String, krad_domain::WorkerNest>,
    linked: HashMap<LedSession, Vec<krad_domain::TerminalId>>,
    usage: usage::Readings,
    git: git::Reads,
    save_error: Option<String>,
    used_resumes: HashMap<EnvironmentName, HashSet<ResumeId>>,
    listings: Listings,
}

#[derive(Default)]
pub(super) struct Shown {
    usage_changed: bool,
    usage_environment: Option<String>,
    placed: Option<usage::Target>,
    pub(super) catalog: Catalog,
    generation: Arc<()>,
    pending_fonts: Option<(String, String)>,
    chat: Option<(AgentRef, AgentPreset)>,
    asked: HashMap<Key, Asked>,
    detected: HashMap<EnvironmentName, std::time::Instant>,
    pub(super) models: Vec<ModelChoice>,
    pub(super) workers: Vec<WorkerInfo>,
    pub(super) subagents: Vec<Subagent>,
}

impl super::Bridge {
    pub(crate) fn worker_session(&self, env: &str, session: krad_domain::SessionId) -> bool {
        self.composer
            .catalog
            .worker_sessions
            .get(env)
            .is_some_and(|sessions| sessions.contains(&session))
    }

    pub(crate) fn worker_nest(&self, env: &str) -> Option<&krad_domain::WorkerNest> {
        self.composer.catalog.nests.get(env)
    }

    pub(crate) fn linked_chats(
        &self,
        env: &str,
        session: krad_domain::SessionId,
        mode: CloseMode,
    ) -> Vec<krad_domain::TerminalId> {
        let key = (EnvironmentName::new(env.to_owned()), session, mode);
        self.composer
            .catalog
            .linked
            .get(&key)
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn save_error(&self) -> Option<&str> {
        self.appearance_error
            .as_deref()
            .or(self.composer.catalog.save_error.as_deref())
    }

    pub(crate) fn appearance(&self) -> Option<&Arc<crate::ui::theme::Source>> {
        self.composer.catalog.listings.appearance.as_ref()
    }

    pub(crate) fn terminal_preferences(&self) -> &(krad_domain::CopyMode, krad_domain::FontChoice) {
        &self.composer.catalog.listings.terminal
    }

    pub(crate) fn code_size(&self) -> Option<krad_domain::FontSize> {
        self.composer.catalog.listings.code_size
    }

    pub(crate) fn apply_fonts(&mut self, tx: &mut rune::Tx) {
        if let Some((sans, mono)) = self.composer.pending_fonts.take() {
            tx.set_font_families(sans, mono);
        }
    }

    pub(crate) fn cloud_runners(&self) -> &[krad_domain::CloudRunner] {
        &self.composer.catalog.listings.runners
    }

    pub(crate) fn terminal_agents(&self) -> impl Iterator<Item = AgentPreset> + '_ {
        let listing = &self.composer.catalog.listings;
        AgentPreset::NATIVE
            .into_iter()
            .filter(|agent| agent.program().is_some() && listing.local_agents().contains(agent))
    }

    pub(crate) fn sync_defaults(&self, model: &mut crate::features::chat::start::Model) -> bool {
        self.sync_at(&Host::Local, model)
    }

    pub(crate) fn workspace_host(&self, environment: &str) -> &Host {
        self.composer
            .catalog
            .hosts
            .get(&EnvironmentName::new(environment.to_owned()))
            .unwrap_or(&Host::Local)
    }

    pub(crate) fn workspace_models(
        &self,
        environment: &str,
        harness: AgentPreset,
    ) -> (&[ModelOffer], Option<&str>) {
        let host = self.workspace_host(environment);
        (
            self.composer.catalog.offers(host, harness),
            self.composer.listing(&(host.clone(), harness)).hint(),
        )
    }

    pub(crate) fn workspace_harness(&self, environment: &str) -> AgentPreset {
        let listings = &self.composer.catalog.listings;
        listings
            .defaults
            .as_ref()
            .map_or(krad_domain::DEFAULT_CHAT_HARNESS, |defaults| {
                defaults.workspace_harness(listings.agents(self.workspace_host(environment)))
            })
    }

    pub(crate) fn offered_agents(
        &self,
        environment: &str,
        current: AgentPreset,
    ) -> Vec<(AgentPreset, String)> {
        let listings = &self.composer.catalog.listings;
        let available = listings.agents(self.workspace_host(environment));
        listings.defaults.as_ref().map_or_else(
            || crate::features::chat::start::Defaults::default().offered(current, available),
            |defaults| defaults.offered(current, available),
        )
    }

    pub(crate) fn sync_workspace_defaults(
        &self,
        environment: &str,
        model: &mut crate::features::chat::start::Model,
    ) -> bool {
        self.sync_at(self.workspace_host(environment), model)
    }

    pub(crate) fn request_workspace_models(&mut self, environment: String, harness: AgentPreset) {
        let host = self.workspace_host(&environment).clone();
        if host.is_local() {
            self.request_models(harness);
        } else {
            self.request_at(EnvironmentName::new(environment), host, harness);
        }
    }

    fn sync_at(&self, host: &Host, model: &mut crate::features::chat::start::Model) -> bool {
        let listings = &self.composer.catalog.listings;
        listings.defaults.as_ref().is_some_and(|defaults| {
            model.sync_defaults(
                &self.composer.generation,
                defaults,
                listings.agents(host),
                |h| self.composer.catalog.offers(host, h),
            )
        })
    }

    pub(crate) fn local_models(&self, harness: AgentPreset) -> &[ModelOffer] {
        self.composer.catalog.offers(&Host::Local, harness)
    }

    pub(crate) fn local_model_listing(&self, harness: AgentPreset) -> ModelListing<'_> {
        self.composer.listing(&(Host::Local, harness))
    }

    pub(crate) fn chat_model_listing(&self, key: &AgentRef) -> ModelListing<'_> {
        let Some(chat) = self.live_chat(key) else {
            return ModelListing::Unavailable;
        };
        self.composer
            .catalog
            .hosts
            .get(&key.environment)
            .map_or(ModelListing::Unavailable, |host| {
                self.composer.listing(&(host.clone(), chat.state.harness))
            })
    }

    pub(crate) fn request_models(&mut self, harness: AgentPreset) {
        self.ask_models(HarnessSpot::default(), (Host::Local, harness));
    }

    pub(super) fn request_models_of(&mut self, chat: &SharedChat) {
        let environment = chat.tail.chat.environment.clone();
        let harness = chat.state.harness;
        let Some(host) = self.composer.catalog.hosts.get(&environment).cloned() else {
            return;
        };
        self.request_at(environment, host, harness);
    }

    fn request_at(&mut self, environment: EnvironmentName, host: Host, harness: AgentPreset) {
        if host.is_remote_shell()
            && !self
                .composer
                .catalog
                .ssh
                .get(&environment)
                .is_some_and(krad_protocol::HostState::is_connected)
        {
            return;
        }
        if self.composer.catalog.listings.is_missing(&host, harness) {
            self.detect_agents(environment);
            return;
        }
        self.ask_models(HarnessSpot::at(environment, None), (host, harness));
    }

    pub(super) fn models_refused(&mut self, key: Key, error: String) {
        if self.composer.asked.contains_key(&key) {
            self.composer.asked.insert(key, Asked::Refused(error));
        }
    }

    fn detect_agents(&mut self, environment: EnvironmentName) {
        let recent = self
            .composer
            .detected
            .get(&environment)
            .is_some_and(|at| at.elapsed() < DETECT_PACE);
        if recent || !self.connected {
            return;
        }
        let Some(link) = &self.link else {
            return;
        };
        let command = HostCommand::DetectAgents {
            environment: environment.clone(),
        };
        if link.send.send(super::Request::Connect(command)).is_ok() {
            self.composer
                .detected
                .insert(environment, std::time::Instant::now());
        }
    }

    fn ask_models(&mut self, spot: HarnessSpot, key: Key) {
        if !self.connected || !self.composer.wants(&key) {
            return;
        }
        let Some(link) = &self.link else {
            return;
        };
        if link
            .send
            .send(super::Request::Models(spot, key.clone()))
            .is_ok()
        {
            self.composer
                .asked
                .insert(key, Asked::Pending(std::time::Instant::now()));
        }
    }

    pub(crate) fn resume_in_use(&self, environment: &str, resume: &ResumeId) -> bool {
        self.composer
            .catalog
            .used_resumes
            .get(&EnvironmentName::new(environment.to_owned()))
            .is_some_and(|used| used.contains(resume))
    }

    #[cfg(test)]
    pub(crate) fn set_archive_agents(&mut self, agents: Vec<(AcpAgentId, String)>) {
        self.archive_agents = Some(agents);
    }

    pub(crate) fn acp_agents(&self, environment: &str) -> Vec<(AcpAgentId, String)> {
        #[cfg(test)]
        if let Some(agents) = &self.archive_agents {
            return agents.clone();
        }
        let host = self.workspace_host(environment);
        let listing = &self.composer.catalog.listings;
        listing
            .acp_agents
            .iter()
            .filter(|(id, _)| listing.installed(host, AgentPreset::Acp(*id)))
            .cloned()
            .collect()
    }

    pub(crate) fn project_git(&self, environment: &str, root: &Path) -> Option<&Arc<GroupGit>> {
        let catalog = &self.composer.catalog;
        let (_, host) = catalog
            .hosts
            .iter()
            .find(|(name, _)| name.as_str() == environment)?;
        catalog.git.at(host, root)
    }
}

impl Shown {
    pub(super) fn replace(&mut self, catalog: Catalog, chat: Option<&SharedChat>) {
        if self.catalog.listings.families != catalog.listings.families {
            self.pending_fonts.clone_from(&catalog.listings.families);
        }
        self.generation = Arc::default();
        self.usage_changed = true;
        self.catalog = catalog;
        self.chat = None;
        self.show(chat);
    }

    pub(super) fn lead(&self) -> Option<&AgentRef> {
        self.chat.as_ref().map(|(lead, _)| lead)
    }

    fn wants(&self, key: &Key) -> bool {
        let (host, harness) = key;
        listing::listed_by_runtime(*harness)
            && !self.asked.contains_key(key)
            && !self.catalog.is_listed(host, *harness)
            && self.catalog.listings.failure(key).is_none()
            && self.catalog.listings.installed(host, *harness)
    }

    fn listing(&self, key: &Key) -> ModelListing<'_> {
        let (host, harness) = key;
        listing::state(
            &self.catalog.listings,
            self.asked.get(key),
            key,
            self.catalog.is_listed(host, *harness),
        )
    }

    pub(super) fn effort(&self, chat: &SharedChat) -> (Option<Effort>, Vec<Effort>) {
        let state = &chat.state;
        let options = state.acp.as_ref().map(|acp| acp.options.as_slice());
        if let Some(reported) = options.and_then(AcpEffort::of) {
            return (reported.current.or(state.effort), reported.levels);
        }
        let model = state
            .chosen_model
            .as_ref()
            .map(ModelId::as_str)
            .or(state.model.as_deref());
        (
            state.effort,
            effort::offered(state.harness, model, self.offers(chat)),
        )
    }

    pub(super) fn effort_for(&self, chat: &SharedChat, model: &ModelId) -> EffortSnap {
        let harness = chat.state.harness;
        let model = model.as_str();
        let offers = self.offers(chat);
        let listed = offers.iter().any(|offer| offer.answers_to(model));
        if harness.acp_agent().is_some() || !listed {
            return EffortSnap::Kept;
        }
        snap_effort(
            chat.state.effort,
            &effort::offered(harness, Some(model), offers),
        )
    }

    fn offers(&self, chat: &SharedChat) -> &[ModelOffer] {
        self.catalog
            .hosts
            .get(&chat.tail.chat.environment)
            .map_or(&[][..], |host| {
                self.catalog.offers(host, chat.state.harness)
            })
    }

    pub(super) fn show(&mut self, chat: Option<&SharedChat>) {
        let shown = chat.map(|chat| (chat.tail.chat.clone(), chat.state.harness));
        if shown.is_some() && shown == self.chat {
            return;
        }
        self.chat = shown;
        let Some(chat) = chat else {
            self.models.clear();
            self.workers.clear();
            self.subagents.clear();
            return;
        };
        self.models = self.catalog.models(&chat.tail.chat, chat.state.harness);
        self.subagents = self
            .catalog
            .subagents
            .get(&chat.tail.chat)
            .cloned()
            .unwrap_or_default();
        self.workers = self.subagents.iter().filter_map(Subagent::open).collect();
    }
}

impl Catalog {
    fn listed(&self, host: &Host, harness: AgentPreset) -> &[ModelOffer] {
        self.listed
            .iter()
            .find(|listed| &listed.host == host && listed.harness == harness)
            .map_or(&[], |listed| listed.models.as_slice())
    }

    fn is_listed(&self, host: &Host, harness: AgentPreset) -> bool {
        !self.listed(host, harness).is_empty()
    }

    fn offers(&self, host: &Host, harness: AgentPreset) -> &[ModelOffer] {
        match self.listed(host, harness) {
            [] => self.listings.saved(harness),
            listed => listed,
        }
    }

    pub(super) fn models(&self, chat: &AgentRef, harness: AgentPreset) -> Vec<ModelChoice> {
        let Some(host) = self.hosts.get(&chat.environment) else {
            return Vec::new();
        };
        self.offers(host, harness)
            .iter()
            .filter_map(|offer| choice(offer, harness))
            .collect()
    }
}

pub(super) fn list(
    client: &InProcess,
    spot: HarnessSpot,
    harness: AgentPreset,
) -> Result<(), String> {
    let result = client
        .handle()
        .send(
            client.next_request(),
            Command::Models(ModelsCommand::List { spot, harness }),
        )
        .wait_timeout(REPLY_TIMEOUT);
    match result {
        Ok(Reply::Refused { message, .. }) => Err(message),
        Ok(_) => Ok(()),
        Err(WaitError::TimedOut) => Err(UNCONFIRMED.into()),
        Err(error) => Err(error.to_string()),
    }
}

fn choice(offer: &ModelOffer, harness: AgentPreset) -> Option<ModelChoice> {
    Some(ModelChoice {
        provider: match &offer.source {
            Some(ModelSource::Plan { name, .. }) => name.clone(),
            Some(ModelSource::Provider(provider)) => provider.clone(),
            Some(ModelSource::Free) => FREE.to_owned(),
            None => offer.value.split_once('/').map_or_else(
                || harness.adapted_harness().display_name().to_owned(),
                |(provider, _)| provider.to_owned(),
            ),
        },
        name: if offer.name.trim().is_empty() {
            krad_domain::model_label(&offer.value)
        } else {
            offer.name.clone()
        },
        id: ModelId::parse(&offer.value)?,
        context: offer
            .context
            .map_or_else(String::new, |size| size.label().to_owned()),
    })
}

#[derive(Default)]
struct Fold {
    gateway_state: krad_protocol::GatewayState,
    chosen: Vec<ModelId>,
    ssh: HashMap<EnvironmentName, krad_protocol::HostState>,
    listed: Vec<ListedModels>,
    environments: Vec<EnvironmentData>,
    chats: HashMap<AgentRef, ChatState>,
    asks: HashMap<AgentRef, HashSet<ChatAskId>>,
    turns: team::Turns,
    usage: usage::Readings,
    git: git::Reads,
    save_error: Option<String>,
    settings_error: Option<String>,
    listings: Listings,
}

fn save_failed(problem: &krad_protocol::Problem) -> bool {
    problem.scope == krad_protocol::ProblemScope::Runtime
        && problem.message.starts_with("Could not save state.json:")
}

impl Fold {
    fn replace(&mut self, snapshot: Snapshot) {
        self.save_error = snapshot
            .problems
            .into_iter()
            .rev()
            .find(save_failed)
            .map(|p| p.message);
        self.listed = snapshot.models.listed;
        self.chosen.clone_from(&snapshot.settings.gateway.models);
        self.gateway(snapshot.gateway);
        self.environments = snapshot.environments;
        self.listings
            .replace_hosts(&snapshot.hosts, &self.environments);
        self.ssh = snapshot
            .hosts
            .hosts
            .into_iter()
            .map(|h| (h.environment, h.state))
            .collect();
        self.usage.entries.clear();
        for entry in snapshot.usage.shown {
            self.usage.set(entry);
        }
        self.usage.preferences = Some((
            snapshot.settings.plan_usage.indicator,
            snapshot.settings.plan_usage.warn_at,
        ));
        self.listings.settings(&snapshot.settings);
        self.git.replace(snapshot.git, &self.environments);
        self.asks.clear();
        for ask in snapshot.chats.iter().flat_map(|chat| &chat.asks) {
            self.asks
                .entry(ask.chat.clone())
                .or_default()
                .insert(ask.ask);
        }
        for chat in &snapshot.chats {
            self.turns.replace(chat);
        }
        self.chats = snapshot
            .chats
            .into_iter()
            .map(|chat| (chat.tail.chat, chat.state))
            .collect();
    }

    fn gateway(&mut self, state: krad_protocol::GatewayState) {
        self.gateway_state = state;
        self.refresh_gateway();
    }

    fn refresh_gateway(&mut self) {
        self.listed
            .retain(|entry| entry.harness != AgentPreset::Gateway || entry.host != Host::Local);
        let models = crate::features::settings::gateway::offers(&self.gateway_state, &self.chosen);
        if !models.is_empty() {
            self.list(ListedModels {
                host: Host::Local,
                harness: AgentPreset::Gateway,
                models,
            });
        }
    }

    fn list(&mut self, listed: ListedModels) {
        self.listings.listed(&(listed.host.clone(), listed.harness));
        match self
            .listed
            .iter_mut()
            .find(|kept| kept.host == listed.host && kept.harness == listed.harness)
        {
            Some(kept) => *kept = listed,
            None => self.listed.push(listed),
        }
    }

    fn event(&mut self, event: EventKind) {
        match event {
            EventKind::SettingsNotSaved { error } => {
                self.settings_error = Some(format!("Could not write settings.json: {error}"));
            }
            EventKind::Problem(problem) if save_failed(&problem) => {
                self.save_error = Some(problem.message);
            }
            EventKind::GatewayChanged { state } => self.gateway(state),
            EventKind::ModelsListed { listed, .. } => self.list(listed),
            EventKind::ModelListFailed {
                host,
                harness,
                error,
            } => self.listings.failed((host, harness), error),
            EventKind::LocalAgentsFound(local) => self.listings.found_here(&local),
            EventKind::HostAgentsFound { host, agents, .. } => {
                self.listings.found_at(host, agents);
            }
            EventKind::UsageShown(entry) => self.usage.set(entry),
            EventKind::SettingsChanged { settings } => {
                self.usage.preferences =
                    Some((settings.plan_usage.indicator, settings.plan_usage.warn_at));
                self.settings_error = None;
                self.listings.settings(&settings);
                if self.chosen != settings.gateway.models {
                    self.chosen = settings.gateway.models;
                    self.refresh_gateway();
                }
            }
            EventKind::GitRead(read) => self.git.apply(read, &self.environments),
            EventKind::HostChanged { environment, state } => {
                self.ssh.insert(environment, state);
            }
            EventKind::EnvironmentOpened { environment } => {
                self.ssh.remove(&environment.name);
                self.environments.retain(|env| env.name != environment.name);
                self.environments.push(*environment);
                self.git.retain_open(&self.environments);
            }
            EventKind::EnvironmentClosed { environment } => {
                self.ssh.remove(&environment);
                self.turns.forget(&environment);
                self.environments.retain(|env| env.name != environment);
                self.git.retain_open(&self.environments);
            }
            EventKind::EnvironmentChanged {
                environment,
                changes,
                ..
            } => {
                if let Some(env) = self
                    .environments
                    .iter_mut()
                    .find(|env| env.name == environment)
                {
                    for change in changes {
                        env.apply(change);
                    }
                    self.git.retain_open(&self.environments);
                }
            }
            EventKind::ChatOpened { chat, state } | EventKind::ChatState { chat, state } => {
                self.turns.state(&chat, &state);
                self.chats.insert(chat, *state);
            }
            EventKind::ChatClosed { chat } => {
                self.turns.closed(&chat);
                self.chats.remove(&chat);
                self.asks.remove(&chat);
            }
            EventKind::ChatAsk(ask) => {
                self.asks.entry(ask.chat).or_default().insert(ask.ask);
            }
            EventKind::ChatAskSettled { chat, ask } => {
                if let Some(asks) = self.asks.get_mut(&chat) {
                    asks.remove(&ask);
                }
            }
            EventKind::ChatMessageAdded { chat, message, .. }
            | EventKind::ChatMessageChanged { chat, message, .. } => {
                self.turns.message(&chat, &message);
            }
            _ => {}
        }
    }

    fn linked(&self) -> HashMap<LedSession, Vec<krad_domain::TerminalId>> {
        self.environments
            .iter()
            .flat_map(|env| {
                let led = env.sessions.iter().filter(|session| session.lead.is_some());
                led.flat_map(move |session| {
                    [CloseMode::Archive, CloseMode::Delete].map(|mode| {
                        let key = (env.name.clone(), session.id, mode);
                        (key, mode.linked(env, session.id))
                    })
                })
            })
            .filter(|(_, linked)| !linked.is_empty())
            .collect()
    }

    fn used_resumes(&self) -> HashMap<EnvironmentName, HashSet<ResumeId>> {
        let mut used: HashMap<EnvironmentName, HashSet<ResumeId>> = HashMap::new();
        for env in &self.environments {
            let entry = used.entry(env.name.clone()).or_default();
            entry.extend(env.nodes.iter().filter_map(|node| node.resume.clone()));
            entry.extend(
                env.archive
                    .chats
                    .iter()
                    .map(|chat| chat.chat.resume.clone()),
            );
            entry.extend(
                env.archive
                    .sessions
                    .iter()
                    .flat_map(krad_domain::ArchivedSession::all_chats)
                    .map(|chat| chat.resume.clone()),
            );
        }
        for (chat, state) in &self.chats {
            if let Some(resume) = &state.resume {
                used.entry(chat.environment.clone())
                    .or_default()
                    .insert(resume.clone());
            }
        }
        used
    }

    fn catalog(&self) -> Catalog {
        let subagents: HashMap<_, _> = self
            .environments
            .iter()
            .flat_map(|env| self.leads(env))
            .collect();
        let mut worker_sessions: HashMap<String, HashSet<_>> = HashMap::new();
        for worker in subagents.values().flatten() {
            worker_sessions
                .entry(worker.chat.environment.as_str().to_owned())
                .or_default()
                .extend(worker.session);
        }
        Catalog {
            worker_sessions,
            nests: self
                .environments
                .iter()
                .map(|env| (env.name.as_str().to_owned(), env.worker_nest()))
                .filter(|(_, nest)| !nest.leads.is_empty() || !nest.groups.is_empty())
                .collect(),
            linked: self.linked(),
            ssh: self.ssh.clone(),
            listed: self.listed.clone(),
            hosts: self
                .environments
                .iter()
                .map(|env| (env.name.clone(), env.host.clone()))
                .collect(),
            subagents,
            usage: self.usage.clone(),
            git: self.git.clone(),
            save_error: self
                .settings_error
                .as_ref()
                .or(self.save_error.as_ref())
                .cloned(),
            used_resumes: self.used_resumes(),
            listings: self.listings.clone(),
        }
    }
}

struct Watch {
    feed: Feeds,
    fold: Fold,
}

impl Watch {
    fn receive(&mut self) -> Option<bool> {
        let mut changed = false;
        for _ in 0..BATCH {
            match self.feed.next().now_or_never() {
                None => break,
                Some(None) => return None,
                Some(Some(Feed::Snapshot(snapshot))) => self.fold.replace(snapshot),
                Some(Some(Feed::Event(event))) => self.fold.event(event.kind),
            }
            changed = true;
        }
        Some(changed)
    }
}

pub(super) fn follow(
    client: &InProcess,
    queries: &Receiver<usage::ChatSpend>,
    emit: impl Fn(Catalog),
) {
    let mut watch = Watch {
        feed: client.subscribe(None),
        fold: Fold::default(),
    };
    client.post(Command::Host(
        krad_protocol::HostCommand::DetectLocalAgents {
            place: krad_protocol::AgentPlace::Native,
        },
    ));
    let mut shown = None;
    loop {
        let query = match queries.recv_timeout(PACE) {
            Err(RecvTimeoutError::Timeout) => None,
            Ok(query) => Some(query),
            Err(RecvTimeoutError::Disconnected) => return,
        };
        match watch.receive() {
            None => return,
            Some(false) => {}
            Some(true) => {
                let catalog = watch.fold.catalog();
                if shown.as_ref() != Some(&catalog) {
                    emit(catalog.clone());
                    shown = Some(catalog);
                }
            }
        }
        if let Some(query) = query {
            query.answer(&watch.fold.environments);
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/flows/bridge_catalog/suite.rs"]
mod tests;
