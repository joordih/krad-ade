use super::Action;
use crate::runtime::connect;
use futures::{FutureExt, StreamExt};
use krad_client::{Feeds, InProcess, RuntimeClient};
use krad_domain::{
    AcpAgentId, AgentPreset, CloudRunnerId, Host, IntegrationReport, IntegrationState,
    IntegrationTask, Settings,
};
use krad_protocol::{
    AcpAuthListing, AcpAuthShown, AgentPlace, Answer, ChatCommand, Command, EventKind, Feed,
    GatewayCommand, GatewayState, HarnessChecked, HarnessSpot, HealthCommand, IntegrationCommand,
    ListedModels, LocalAgents, ModelsCommand, Reply, RunnerLogins, RunnerShown, RunnersSnapshot,
    Scope, SettingsCommand, Snapshot,
};
use krad_runtime::Pending;
use std::time::Duration;

const BATCH: usize = 256;
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
const INTEGRATION_TIMEOUT: Duration = Duration::from_secs(60);
const STOPPED: &str = "The runtime stopped while watching settings.";
const UNCONFIRMED: &str = "The runtime did not confirm the request.";
const NO_LOCAL_WORKSPACE: &str = "Open a local workspace to manage the agent integration.";
const UNEXPECTED_ANSWER: &str = "The runtime answered with an unexpected result.";
const NOT_SAVED: &str = "Could not write settings.json";
const FENCE_ROUNDS: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Integration {
    Current,
    Missing,
    Failed(String),
}

impl From<&IntegrationReport> for Integration {
    fn from(report: &IntegrationReport) -> Self {
        if let Some(error) = report.items.iter().find_map(|item| item.error.as_ref()) {
            return Self::Failed(error.clone());
        }
        let current = !report.items.is_empty()
            && report
                .items
                .iter()
                .all(|item| item.state == IntegrationState::Current);
        if current {
            Self::Current
        } else {
            Self::Missing
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Loaded {
    pub(crate) settings: Settings,
    pub(crate) health: Vec<HarnessChecked>,
    pub(crate) gateway: GatewayState,
    pub(crate) models: Vec<ListedModels>,
    pub(crate) agents: Vec<(Host, Vec<AgentPreset>)>,
    pub(crate) runners: RunnersSnapshot,
}

impl From<Snapshot> for Loaded {
    fn from(snapshot: Snapshot) -> Self {
        let environments = &snapshot.environments;
        let agents = snapshot
            .hosts
            .hosts
            .into_iter()
            .filter_map(|found| {
                let env = environments
                    .iter()
                    .find(|env| env.name == found.environment)?;
                (!env.host.is_local()).then(|| (env.host.clone(), found.agents))
            })
            .chain(snapshot.hosts.local.into_iter().filter_map(found_here))
            .collect();
        Self {
            models: snapshot.models.listed,
            agents,
            settings: *snapshot.settings,
            health: snapshot.health.checks,
            gateway: snapshot.gateway,
            runners: *snapshot.runners,
        }
    }
}

fn found_here(local: LocalAgents) -> Option<(Host, Vec<AgentPreset>)> {
    (local.place == AgentPlace::Native).then_some((Host::Local, local.agents))
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Update {
    Loaded(Box<Loaded>),
    Changed(Box<Settings>),
    Saved(Box<Settings>),
    NotSaved(String),
    Health(HarnessChecked),
    Gateway(GatewayState),
    Integration(Integration),
    Models(ListedModels),
    Agents(Host, Vec<AgentPreset>),
    Runner(RunnerShown),
    RunnerLogins(RunnerLogins),
    RunnerGone(CloudRunnerId),
    AcpAuth(AcpAuthShown),
    AcpAuthAnswered(HarnessSpot, AcpAgentId, Option<AcpAuthListing>),
    AcpLogoutFailed(HarnessSpot, AcpAgentId, String),
    Connect(connect::Update),
    Refused(String),
}

pub(crate) struct Watch {
    feed: Feeds,
}

pub(crate) fn watch(client: &InProcess) -> Watch {
    Watch {
        feed: client.subscribe(None),
    }
}

impl Watch {
    pub(crate) fn poll(&mut self) -> Result<Vec<Update>, String> {
        let mut updates = Vec::new();
        for _ in 0..BATCH {
            match self.feed.next().now_or_never() {
                None => break,
                Some(None) => return Err(STOPPED.to_owned()),
                Some(Some(Feed::Snapshot(snapshot))) => {
                    updates.push(Update::Loaded(Box::new(Loaded::from(snapshot))));
                }
                Some(Some(Feed::Event(event))) => updates.extend(update_of(event.kind)),
            }
        }
        Ok(updates)
    }
}

fn update_of(kind: EventKind) -> Option<Update> {
    match kind {
        EventKind::SettingsChanged { settings } => Some(Update::Changed(settings)),
        EventKind::SettingsNotSaved { error } => Some(Update::NotSaved(not_saved(&error))),
        EventKind::HarnessChecked(checked) => Some(Update::Health(checked)),
        EventKind::GatewayChanged { state } => Some(Update::Gateway(state)),
        EventKind::ModelsListed { listed, .. } => Some(Update::Models(listed)),
        EventKind::LocalAgentsFound(local) => {
            found_here(local).map(|(host, agents)| Update::Agents(host, agents))
        }
        EventKind::HostAgentsFound { host, agents, .. } => Some(Update::Agents(host, agents)),
        EventKind::RunnerChanged(shown) => Some(Update::Runner(shown)),
        EventKind::RunnerLoginsChanged(logins) => Some(Update::RunnerLogins(logins)),
        EventKind::RunnerRemoved(removed) => Some(Update::RunnerGone(removed.runner)),
        EventKind::AcpAuth(shown) => Some(Update::AcpAuth(shown)),
        _ => None,
    }
}

pub(crate) struct AuthAsk {
    spot: HarnessSpot,
    agent: AcpAgentId,
    answer: Pending<Answer>,
}

impl AuthAsk {
    pub(crate) fn send(
        client: &InProcess,
        spot: HarnessSpot,
        agent: AcpAgentId,
    ) -> Result<Self, AcpAuthListing> {
        let handle = client.handle();
        let command = Command::Chat(ChatCommand::AcpAuthStatus {
            spot: spot.clone(),
            agent,
        });
        let (reply, answer) = handle.send_asking(handle.next_request(), command);
        let error = match reply.wait_timeout(REPLY_TIMEOUT) {
            Ok(Reply::Accepted) => {
                return Ok(Self {
                    spot,
                    agent,
                    answer,
                })
            }
            Ok(Reply::Refused { message, .. }) => message,
            Err(_) => UNCONFIRMED.to_owned(),
        };
        Err(AcpAuthListing::Failed { error })
    }

    pub(crate) fn poll(&mut self) -> Option<Update> {
        let answer = (&mut self.answer).now_or_never()?;
        let listing = match answer {
            Ok(Answer::AcpAuth(listing)) => Some(*listing),
            Ok(Answer::Failed { message, .. }) => Some(AcpAuthListing::Failed { error: message }),
            _ => None,
        };
        Some(Update::AcpAuthAnswered(
            self.spot.clone(),
            self.agent,
            listing,
        ))
    }
}

pub(crate) fn run(client: &InProcess, action: Action) -> Option<Update> {
    let outcome = match action {
        Action::Subscribe | Action::AcpAuthStatus { .. } | Action::Connect(_) => return None,
        Action::Save(settings) => save(client, settings).map(Some),
        Action::CheckHealth(spot) => {
            send(client, Command::Health(HealthCommand::Check { spot })).map(|()| None)
        }
        Action::CheckGateway(url) => send(
            client,
            Command::Gateway(GatewayCommand::Check { url, key: None }),
        )
        .map(|()| None),
        Action::ListModels(spot, harness) => send(
            client,
            Command::Models(ModelsCommand::List { spot, harness }),
        )
        .map(|()| None),
        Action::Runner(command) => send(client, Command::Runner(command)).map(|()| None),
        Action::AcpLogout { spot, agent } => {
            let command = Command::Chat(ChatCommand::AcpLogout {
                spot: spot.clone(),
                agent,
            });
            Ok(match send(client, command) {
                Ok(()) => None,
                Err(error) => Some(Update::AcpLogoutFailed(spot, agent, error)),
            })
        }
        Action::IntegrationStatus => integration(client, IntegrationTask::Status).map(Some),
        Action::InstallIntegration => integration(client, IntegrationTask::Setup).map(Some),
    };
    outcome.unwrap_or_else(|error| Some(Update::Refused(error)))
}

pub(crate) fn send(client: &InProcess, command: Command) -> Result<(), String> {
    let handle = client.handle();
    match handle
        .send(handle.next_request(), command)
        .wait_timeout(REPLY_TIMEOUT)
        .map_err(|_| UNCONFIRMED)?
    {
        Reply::Accepted => Ok(()),
        Reply::Refused { message, .. } => Err(message),
    }
}

fn save(client: &InProcess, settings: Box<Settings>) -> Result<Update, String> {
    let mut heard = client.subscribe(None);
    send(
        client,
        Command::Settings(SettingsCommand::Save { settings }),
    )?;
    let handle = client.handle();
    handle
        .settle()
        .wait_timeout(REPLY_TIMEOUT)
        .map_err(|_| UNCONFIRMED)?;
    let mut snapshot = None;
    for _ in 0..FENCE_ROUNDS {
        snapshot = Some(
            handle
                .snapshot(Scope::Runtime)
                .wait_timeout(REPLY_TIMEOUT)
                .map_err(|_| UNCONFIRMED)?,
        );
    }
    if let Some(error) = write_failure(&mut heard)? {
        return Ok(Update::NotSaved(error));
    }
    snapshot
        .map(|snapshot| Update::Saved(snapshot.settings))
        .ok_or_else(|| UNCONFIRMED.to_owned())
}

fn write_failure(heard: &mut Feeds) -> Result<Option<String>, String> {
    let mut failure = None;
    loop {
        match heard.next().now_or_never() {
            None => return Ok(failure),
            Some(None) => return Err(STOPPED.to_owned()),
            Some(Some(Feed::Event(event))) => {
                if let EventKind::SettingsNotSaved { error } = event.kind {
                    failure = Some(not_saved(&error));
                }
            }
            Some(Some(Feed::Snapshot(_))) => {}
        }
    }
}

fn not_saved(error: &str) -> String {
    format!("{NOT_SAVED}: {error}")
}

fn integration(client: &InProcess, task: IntegrationTask) -> Result<Update, String> {
    let handle = client.handle();
    let environment = handle
        .snapshot(Scope::Runtime)
        .wait_timeout(REPLY_TIMEOUT)
        .map_err(|_| UNCONFIRMED)?
        .environments
        .into_iter()
        .find(|env| env.host.is_local())
        .ok_or(NO_LOCAL_WORKSPACE)?
        .name;
    let command = Command::Integration(IntegrationCommand::Run {
        environment,
        task,
        agents: Vec::new(),
    });
    let (reply, answer) = handle.send_asking(handle.next_request(), command);
    if let Reply::Refused { message, .. } =
        reply.wait_timeout(REPLY_TIMEOUT).map_err(|_| UNCONFIRMED)?
    {
        return Err(message);
    }
    match answer
        .wait_timeout(INTEGRATION_TIMEOUT)
        .map_err(|_| UNCONFIRMED)?
    {
        Answer::Integration { report } => Ok(Update::Integration(Integration::from(&*report))),
        Answer::Failed { message, .. } => Err(message),
        _ => Err(UNEXPECTED_ANSWER.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{
        AppearanceMode, EnvironmentData, EnvironmentName, Host, IntegrationAgent, IntegrationItem,
        IntegrationItemKind, IntegrationScope,
    };
    use krad_runtime::{Runtime, RuntimeSetup};
    use std::path::PathBuf;
    use std::time::Instant;

    const SETTLE: Duration = Duration::from_secs(3);
    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn client(setup: RuntimeSetup) -> Result<InProcess, Box<dyn std::error::Error>> {
        Ok(InProcess::new(Runtime::start(setup)?))
    }

    fn drain(client: &InProcess, watch: &mut Watch) -> Result<Vec<Update>, String> {
        client
            .handle()
            .settle()
            .wait_timeout(SETTLE)
            .map_err(|e| e.to_string())?;
        let deadline = Instant::now() + SETTLE;
        let mut updates = Vec::new();
        while updates.is_empty() && Instant::now() < deadline {
            updates = watch.poll()?;
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(updates)
    }

    #[test]
    fn subscribing_loads_the_runtime_settings_and_saving_reports_them_back() -> TestResult {
        let mut setup = RuntimeSetup::default();
        setup.settings.settings.appearance = AppearanceMode::Light;
        let client = client(setup)?;
        let mut watch = watch(&client);
        let first = drain(&client, &mut watch)?;
        let Some(Update::Loaded(loaded)) = first.first() else {
            return Err("missing snapshot".into());
        };
        assert_eq!(loaded.settings.appearance, AppearanceMode::Light);

        let edited = Settings {
            appearance: AppearanceMode::Dark,
            ..loaded.settings.clone()
        };
        let saved = run(&client, Action::Save(Box::new(edited.clone())));
        assert_eq!(saved, Some(Update::Saved(Box::new(edited.clone()))));
        let heard = drain(&client, &mut watch)?;
        assert!(heard.contains(&Update::Changed(Box::new(edited))));
        Ok(())
    }

    #[test]
    fn a_gateway_check_without_an_endpoint_stays_offline_and_is_heard() -> TestResult {
        let client = client(RuntimeSetup::default())?;
        let mut watch = watch(&client);
        drain(&client, &mut watch)?;
        assert_eq!(run(&client, Action::CheckGateway(None)), None);
        let heard = drain(&client, &mut watch)?;
        assert!(heard.contains(&Update::Gateway(GatewayState::Unset)));
        Ok(())
    }

    #[test]
    fn integration_needs_a_local_workspace_and_subscribe_sends_nothing() -> TestResult {
        let mut setup = RuntimeSetup::default();
        let mut remote = EnvironmentData::empty(EnvironmentName::new("remote".to_owned()));
        remote.host = Host::Ssh {
            destination: "example.invalid".parse()?,
        };
        setup.environments.state.environments.push(remote);
        let client = client(setup)?;
        assert_eq!(run(&client, Action::Subscribe), None);
        assert_eq!(
            run(&client, Action::InstallIntegration),
            Some(Update::Refused(NO_LOCAL_WORKSPACE.to_owned()))
        );
        Ok(())
    }

    #[test]
    fn reports_read_as_current_missing_or_failed() {
        let item = |state, error: Option<&str>| IntegrationItem {
            kind: IntegrationItemKind::Skill,
            agents: vec![IntegrationAgent::Claude],
            path: PathBuf::from("skill"),
            state,
            action: None,
            error: error.map(str::to_owned),
        };
        let report = |items| IntegrationReport {
            task: IntegrationTask::Status,
            scope: IntegrationScope::User,
            dry_run: false,
            agents: Vec::new(),
            items,
        };
        assert_eq!(
            Integration::from(&report(vec![item(IntegrationState::Current, None)])),
            Integration::Current
        );
        assert_eq!(
            Integration::from(&report(vec![
                item(IntegrationState::Current, None),
                item(IntegrationState::Outdated, None)
            ])),
            Integration::Missing
        );
        assert_eq!(Integration::from(&report(Vec::new())), Integration::Missing);
        assert_eq!(
            Integration::from(&report(vec![item(
                IntegrationState::Missing,
                Some("denied")
            )])),
            Integration::Failed("denied".to_owned())
        );
    }
}
