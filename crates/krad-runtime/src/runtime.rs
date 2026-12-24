use krad_domain::{AcpAgentId, EnvironmentName, ResumeId};
use krad_protocol::{EventKind, HarnessSpot, Problem, Seq};
use krad_store::{ChatImages, Secrets};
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

mod acp_auth;
mod acp_listing;
mod acp_sessions;
mod agent_commands;
mod agent_states;
mod antigravity;
mod archive_change;
pub use archive_change::{ArchiveAction, ArchiveChange, CloseMode};
mod archive_files;
mod batches;
mod bus_git;
mod chat_images;
mod chatting;
mod ci_fixing;
mod cloud_hosting;
mod cloud_moving;
mod cloud_nodes;
mod cloud_results;
mod clouding;
mod code_host_watch;
mod commands;
mod digesting;
mod effects;
mod elsewhere;
mod file_asks;
mod finished_jobs;
mod following;
mod git_acts;
mod gitting;
mod harness_spots;
mod history_asks;
mod hooking;
mod host_asks;
mod hosting;
mod integrating;
mod keystrokes;
mod kraddie_bus;
mod kraddie_chats;
mod kraddie_commands;
mod kraddie_following;
mod kraddie_rounds;
mod kraddie_runs;
mod kraddie_worktrees;
mod launching;
mod move_proposals;
mod parts;
mod performing;
mod prompting;
mod removing;
mod replies;
mod reporting;
mod reviewing;
mod runner_lines;
mod runner_logins;
mod runner_return;
mod runner_ssh_sign_in;
mod runner_webhooks;
mod running;
mod session_asks;
mod session_changes;
mod session_events;
mod settling;
mod setup;
mod sign_in_launches;
mod signing_in;
mod starting;
mod target_asks;
mod team;
mod terminal_targets;
mod ticking;
mod variant_bus;
mod variant_picks;
mod variant_progress;
mod variant_recovery;
mod variant_runs;
mod waiting;
mod worker_worktrees;
mod working;
pub use team::{TeamEvent, TeamRequest, TeamRole};

pub(crate) use self::acp_auth::AcpAuthDone;
pub(crate) use self::chat_images::ChatImageDone;
pub(crate) use self::ci_fixing::PendingFix;
pub(crate) use self::kraddie_following::LinesCounted;
pub(crate) use self::kraddie_runs::RunPlan;
pub(crate) use self::launching::AttachedLine;

pub(crate) use self::replies::{answer_to, refused, AnswerSink};
pub use self::setup::RuntimeSetup;
pub(crate) use self::sign_in_launches::SignInEnvRead;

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
    antigravity: antigravity::Antigravity,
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
    teams: Vec<team::Run>,
    workers: Workers,
    sessions_seen: session_events::SessionsSeen,
    agent_states: agent_states::AgentStates,
    prompted: crate::attention::prompted::Prompted,
    moves: move_proposals::MoveProposals,
    performing: performing::Performing,
    git: Git,
    kraddies: Kraddies,
    typist: Typist,
    secrets: Secrets,
    chat_images: Option<ChatImages>,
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
