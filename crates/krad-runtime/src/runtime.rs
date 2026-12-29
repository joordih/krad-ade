use krad_domain::{AcpAgentId, EnvironmentName, ResumeId};
use krad_protocol::{EventKind, HarnessSpot, Problem, Seq};
use krad_store::{Artifacts, ChatImages, Secrets};
use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use crate::app_events::AppEvents;
use crate::attention::Attention;
use crate::bus::Bus;
use crate::chats::{Chats, EditorBuffers};
use crate::clock::RuntimeClock;
use crate::cloud::runners::Runners;
use crate::cloud::runs::CloudRuns;
use crate::cloud::CloudSessions;
use crate::environments::Environments;
use crate::files::asks::Uploads;
use crate::files::watch::FolderWatches;
use crate::harnesses::adapters::AcpAdapters;
use crate::harnesses::gateway::Gateway;
use crate::harnesses::health::Health;
use crate::harnesses::launches::Launches;
use crate::harnesses::models::Models;
use crate::harnesses::opencode::OpencodeServers;
use crate::harnesses::usage::Usage;
use crate::hosts::Hosts;
use crate::jobs::Jobs;
use crate::kraddies::Kraddies;
use crate::repo::code_hosts::CodeHostWatch;
use crate::repo::git::Git;
use crate::repo::reviews::Reviews;
use crate::settings::AppSettings;
use crate::terminals::typist::Typist;
use crate::terminals::Terminals;
use crate::workers::Workers;

pub use crate::runtime::sessions::archive_change::{ArchiveAction, ArchiveChange, CloseMode};
mod batches;
mod chats;
mod cloud;
mod commands;
mod effects;
mod file_asks;
mod finished_jobs;
mod hosts;
mod integrating;
mod kraddies;
mod parts;
mod performing;
mod repo;
mod sessions;
mod settling;
mod setup;
mod starting;
mod terminals;
mod ticking;
mod variants;
mod waiting;
mod workers;
pub use crate::runtime::workers::team::{TeamEvent, TeamRequest, TeamRole};

pub(crate) use crate::runtime::chats::acp_auth::AcpAuthDone;
pub(crate) use crate::runtime::chats::artifacts::ArtifactSaved;
pub(crate) use crate::runtime::chats::images::ChatImageDone;
pub(crate) use crate::runtime::kraddies::following::LinesCounted;
pub(crate) use crate::runtime::kraddies::runs::RunPlan;
pub(crate) use crate::runtime::repo::ci_fixing::PendingFix;
pub(crate) use crate::runtime::terminals::launching::AttachedLine;

pub use self::setup::RuntimeSetup;
pub(crate) use crate::replies::{answer_to, refused, AnswerSink};
pub(crate) use crate::runtime::terminals::sign_in_launches::SignInEnvRead;

const UNSUPPORTED_COMMAND: &str = "this runtime does not know the command";
const NO_BUS: &str = "this runtime serves no agent bus";
const MAX_RUNTIME_PROBLEMS: usize = 16;

#[derive(Debug)]
pub struct Runtime {
    seq: Seq,
    outbox: Vec<EventKind>,
    subscriber_count: usize,
    bus: Option<Bus>,
    events: AppEvents,
    attention: Attention,
    antigravity: chats::antigravity::Antigravity,
    jobs: Jobs,
    health: Health,
    usage: Usage,
    usage_spot: Option<HarnessSpot>,
    models: Models,
    environments: Environments,
    terminals: Terminals,
    hosts: Hosts,
    chats: Chats,
    acp_deletions: HashSet<(EnvironmentName, AcpAgentId, ResumeId)>,
    adapters: AcpAdapters,
    buffers: EditorBuffers,
    code_hosts: CodeHostWatch,
    reviews: Reviews,
    runners: Runners,
    cloud: CloudSessions,
    cloud_runs: CloudRuns,
    gateway: Gateway,
    opencode: OpencodeServers,
    settings: AppSettings,
    terminals_on_demand: bool,
    launches: Launches,
    teams: Vec<workers::team::Run>,
    workers: Workers,
    sessions_seen: sessions::events::SessionsSeen,
    agent_states: terminals::agent_states::AgentStates,
    prompted: crate::attention::prompted::Prompted,
    moves: cloud::move_proposals::MoveProposals,
    performing: performing::Performing,
    git: Git,
    kraddies: Kraddies,
    typist: Typist,
    secrets: Secrets,
    chat_images: Option<ChatImages>,
    artifacts: Option<Artifacts>,
    uploads: Uploads,
    folders: FolderWatches,
    last_archive_sweep: Option<Instant>,
    problems: Vec<Problem>,
    clock: RuntimeClock,
    stopped: Arc<AtomicBool>,
}

impl Runtime {
    pub(super) fn record_problem(&mut self, problem: Problem) {
        if self.problems.len() >= MAX_RUNTIME_PROBLEMS {
            self.problems.remove(0);
        }
        self.problems.push(problem.clone());
        self.outbox.push(EventKind::Problem(problem));
    }
}
