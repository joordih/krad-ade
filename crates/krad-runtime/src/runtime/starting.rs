use krad_domain::UsageBudget;
use std::io;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::Arc;
use std::thread;

use crate::app_events::AppEvents;
use crate::attention::Attention;
use crate::bus::{open, Bus, BusAccess};
use crate::chats::{Chats, EditorBuffers};
use crate::clock::RuntimeClock;
use crate::cloud::runners::Runners;
use crate::cloud::runs::CloudRuns;
use crate::cloud::CloudSessions;
use crate::environments::Environments;
use crate::files::asks::Uploads;
use crate::files::watch::FolderWatches;
use crate::handle::{RuntimeHandle, StopGuard};
use crate::harnesses::adapters::AcpAdapters;
use crate::harnesses::gateway::Gateway;
use crate::harnesses::health::Health;
use crate::harnesses::launches::{LaunchedViews, Launches};
use crate::harnesses::models::Models;
use crate::harnesses::opencode::{OpencodeDirectory, OpencodeServers};
use crate::harnesses::usage::Usage;
use crate::hosts::Hosts;
use crate::input::Input;
use crate::jobs::Jobs;
use crate::kraddies::{Kraddies, KraddiesSetup};
use crate::repo::code_hosts::CodeHostWatch;
use crate::repo::git::Git;
use crate::repo::reviews::Reviews;
use crate::settings::AppSettings;
use crate::terminals::typist::Typist;
use crate::terminals::Terminals;
use crate::workers::Workers;
use krad_protocol::{Problem, Seq};
use krad_store::{Artifacts, ChatImages, Secrets};

use super::{Runtime, RuntimeSetup};
use crate::runtime::chats::antigravity;
use crate::runtime::sessions::events::SessionsSeen;

const THREAD_NAME: &str = "krad-runtime";
const INPUT_CAPACITY: usize = 1024;

struct Owned {
    events: AppEvents,
    usage: Usage,
    environments: Environments,
    hosts: Hosts,
    opencode: OpencodeDirectory,
    settings: AppSettings,
    terminals_on_demand: bool,
    views: LaunchedViews,
    kraddies: KraddiesSetup,
    secrets: Secrets,
    chat_images: Option<ChatImages>,
    artifacts: Option<Artifacts>,
    problems: Vec<Problem>,
    clock: RuntimeClock,
}

impl Runtime {
    /// # Errors
    ///
    /// Fails when the runtime's thread cannot be spawned.
    #[tracing::instrument(skip_all)]
    pub fn start(setup: RuntimeSetup) -> io::Result<RuntimeHandle> {
        let (inbox, input) = sync_channel(INPUT_CAPACITY);
        let stopped = Arc::new(AtomicBool::new(false));
        let access = setup.bus.and_then(|bus| {
            open(bus, inbox.clone(), Arc::clone(&stopped))
                .inspect_err(|error| tracing::warn!(%error, "the agent bus could not start"))
                .ok()
                .map(Arc::new)
        });
        let events = AppEvents::start(setup.events, &setup.secrets, &inbox);
        let usage = Usage::new(Arc::new(UsageBudget::default()));
        let environments =
            Environments::start(setup.environments, setup.save_after_client_edits, &inbox);
        let settings = AppSettings::start(setup.settings, &inbox);
        let host_context = setup.host_tools.context(settings.current.host_timeouts);
        let (hosts, links) = Hosts::new(access.clone(), host_context);
        let opencode = OpencodeDirectory::default();
        let views = LaunchedViews::default();
        let owned = Owned {
            events,
            usage,
            environments,
            hosts,
            opencode: opencode.clone(),
            settings,
            terminals_on_demand: setup.terminals_on_demand,
            views: views.clone(),
            kraddies: setup.kraddies,
            secrets: setup.secrets,
            chat_images: setup.chat_images,
            artifacts: setup.artifacts,
            problems: setup.startup_problems,
            clock: setup.clock,
        };
        let secrets = owned.secrets.clone();
        let shared_access = access.clone();
        let runtime_inbox = inbox.clone();
        let handle_stopped = Arc::clone(&stopped);
        let guard_stopped = Arc::clone(&handle_stopped);
        let own_runner = setup.own_runner;
        thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                let mut runtime = Self::idle(shared_access, owned, &runtime_inbox, stopped);
                let _stop_guard = StopGuard::new(guard_stopped);
                runtime.adopt_own_runner(own_runner);
                runtime.owe_reports_of_earlier_runs();
                super::batches::RuntimeLoop::new(runtime).run(&input);
            })?;
        tracing::info!("runtime started");
        Ok(RuntimeHandle::new(
            inbox,
            access,
            (links, opencode, views, secrets),
            handle_stopped,
        ))
    }

    fn idle(
        access: Option<Arc<BusAccess>>,
        owned: Owned,
        inbox: &SyncSender<Input>,
        stopped: Arc<AtomicBool>,
    ) -> Self {
        let sessions_seen = SessionsSeen::new(owned.environments.iter());
        Self {
            seq: Seq::default(),
            outbox: Vec::new(),
            subscriber_count: 0,
            bus: access.map(|access| Bus::new(access, inbox.clone())),
            events: owned.events,
            attention: Attention::default(),
            antigravity: antigravity::Antigravity::default(),
            jobs: Jobs::new(inbox.clone()),
            health: Health::default(),
            usage: owned.usage,
            usage_spot: None,
            models: Models::default(),
            environments: owned.environments,
            terminals: Terminals::new(inbox.clone()),
            hosts: owned.hosts,
            chats: Chats::new(inbox.clone()),
            acp_deletions: std::collections::HashSet::new(),
            adapters: AcpAdapters::default(),
            buffers: EditorBuffers::default(),
            code_hosts: CodeHostWatch::default(),
            reviews: Reviews::default(),
            runners: Runners::default(),
            cloud: CloudSessions::default(),
            cloud_runs: CloudRuns::default(),
            gateway: Gateway::default(),
            opencode: OpencodeServers::new(inbox.clone(), owned.opencode),
            settings: owned.settings,
            terminals_on_demand: owned.terminals_on_demand,
            launches: Launches::new(owned.views, inbox.clone()),
            teams: Vec::new(),
            workers: Workers::default(),
            sessions_seen,
            agent_states: super::terminals::agent_states::AgentStates::default(),
            prompted: crate::attention::prompted::Prompted::default(),
            moves: super::cloud::move_proposals::MoveProposals::default(),
            performing: super::performing::Performing::default(),
            git: Git::default(),
            kraddies: Kraddies::start(owned.kraddies, inbox.clone()),
            typist: Typist::default(),
            secrets: owned.secrets,
            chat_images: owned.chat_images,
            artifacts: owned.artifacts,
            uploads: Uploads::default(),
            folders: FolderWatches::default(),
            last_archive_sweep: None,
            problems: owned.problems,
            clock: owned.clock,
            stopped,
        }
    }
}
