use super::launch::{Failure, Job, Launch, Program, Site};
use super::records::{Record, State, FILES_CHANGED};
use super::{
    in_background, Effect, Host, Message, Place, Reach, RunId, SlotKey, Work, NOT_CONNECTED,
};
use krad_domain::{EnvironmentName, ExtensionId};
use krad_extensions::api::manifest::{Activation, ExtensionManifest, Placement};
use krad_extensions::api::protocol::{AppInfo, Feature, InitializeParams};
use krad_extensions::api::view::Tone;
use krad_extensions::api::CURRENT_API;
use krad_extensions::program::{ProgramConnection, RestartPolicy};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

const MAX_DEFERRED: usize = 32;
const SHOWN_LOG_LINES: usize = 200;
const TOO_MANY_WAITING: &str = "It is still starting and has too many requests waiting.";
const GAVE_UP: &str = "It stopped too often and was not started again.";
const RETRY_HINT: &str = "Open Settings › Extensions to try again.";
const FEATURES: [Feature; 11] = [
    Feature::Views,
    Feature::Commands,
    Feature::Window,
    Feature::Terminals,
    Feature::Files,
    Feature::Workspace,
    Feature::Settings,
    Feature::Secrets,
    Feature::Tools,
    Feature::Events,
    Feature::HostKinds,
];

type Deferred = Vec<Work>;

pub(super) enum Slot {
    Waiting(Deferred),
    Starting {
        run: RunId,
        deferred: Deferred,
    },
    Initializing {
        run: RunId,
        program: Program,
        deferred: Deferred,
    },
    Running {
        run: RunId,
        program: Program,
    },
    Resting {
        until: Instant,
        deferred: Deferred,
    },
    Failed(Failure),
    Installing {
        run: RunId,
        failure: Failure,
    },
}

impl Slot {
    pub(super) fn problem(&self) -> Option<String> {
        match self {
            Self::Failed(failure) | Self::Installing { failure, .. } => {
                Some(format!("{} {RETRY_HINT}", failure.message))
            }
            _ => None,
        }
    }

    pub(super) const fn run(&self) -> Option<RunId> {
        match self {
            Self::Starting { run, .. }
            | Self::Initializing { run, .. }
            | Self::Running { run, .. }
            | Self::Installing { run, .. } => Some(*run),
            Self::Waiting(_) | Self::Resting { .. } | Self::Failed(_) => None,
        }
    }

    pub(super) const fn connection(&self) -> Option<&ProgramConnection> {
        match self {
            Self::Initializing { program, .. } | Self::Running { program, .. } => {
                Some(&program.connection)
            }
            _ => None,
        }
    }

    pub(super) const fn rests_until(&self) -> Option<Instant> {
        match self {
            Self::Resting { until, .. } => Some(*until),
            _ => None,
        }
    }

    pub(super) fn defer(&mut self, work: Work) -> Option<(Work, String)> {
        match self {
            Self::Waiting(deferred)
            | Self::Starting { deferred, .. }
            | Self::Initializing { deferred, .. }
            | Self::Resting { deferred, .. } => {
                if deferred.len() >= MAX_DEFERRED {
                    return Some((work, TOO_MANY_WAITING.to_owned()));
                }
                deferred.push(work);
                None
            }
            Self::Failed(_) | Self::Installing { .. } | Self::Running { .. } => {
                self.problem().map(|problem| (work, problem))
            }
        }
    }

    fn take_deferred(&mut self) -> Deferred {
        match self {
            Self::Waiting(deferred)
            | Self::Starting { deferred, .. }
            | Self::Initializing { deferred, .. }
            | Self::Resting { deferred, .. } => std::mem::take(deferred),
            Self::Running { .. } | Self::Failed(_) | Self::Installing { .. } => Vec::new(),
        }
    }

    fn into_program(self) -> Option<(Program, Deferred)> {
        match self {
            Self::Initializing {
                program, deferred, ..
            } => Some((program, deferred)),
            Self::Running { program, .. } => Some((program, Vec::new())),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Starting,
    Running,
    Restarting,
    Installing,
    Failed { message: String, can_install: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Activity {
    pub(crate) place: Option<String>,
    pub(crate) phase: Phase,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Status {
    pub(crate) problem: Option<String>,
    pub(crate) has_program: bool,
    pub(crate) activities: Vec<Activity>,
    pub(crate) log: Vec<String>,
    pub(crate) shortcuts: Vec<String>,
}

fn refuse_all(deferred: Deferred, reason: &str) {
    for work in deferred {
        match work {
            Work::Command(_) => {}
            Work::Tool(call) => call.refuse(reason),
            Work::Machine(call) => call.refuse(reason),
        }
    }
}

fn drop_away(program: Program) {
    in_background(move || drop(program));
}

pub(super) fn slot_key(
    manifest: &ExtensionManifest,
    environment: Option<&EnvironmentName>,
) -> Option<SlotKey> {
    let environment = match manifest.program.as_ref()?.placement {
        Placement::App => None,
        Placement::Environment => Some(environment?.clone()),
    };
    Some(SlotKey {
        extension: manifest.id.clone(),
        environment,
    })
}

impl Host {
    pub(super) fn can_run(&self, key: &SlotKey) -> bool {
        key.environment
            .as_ref()
            .is_none_or(|name| self.world.place(name).is_some_and(|place| place.is_ready))
    }

    pub(super) fn activate(&mut self) {
        let mut wanted = Vec::new();
        let mut candidates = Vec::new();
        for manifest in self.manifests() {
            for activation in &manifest.activation {
                match activation {
                    Activation::Startup => {
                        wanted.extend(slot_key(manifest, self.world.active.as_ref()));
                    }
                    Activation::EnvironmentOpened => wanted.extend(
                        self.world
                            .places
                            .iter()
                            .filter_map(|place| slot_key(manifest, Some(&place.name))),
                    ),
                    Activation::WorkspaceContains(_) => {}
                }
            }
            candidates.extend(self.marker_candidates(manifest));
        }
        self.wanted.extend(wanted);
        if candidates.is_empty() {
            return;
        }
        for (key, root, _) in &candidates {
            self.marked.insert((key.extension.clone(), root.clone()));
        }
        let post = self.post.clone();
        in_background(move || {
            let found: Vec<SlotKey> = candidates
                .into_iter()
                .filter(|(_, root, markers)| markers.iter().any(|name| root.join(name).exists()))
                .map(|(key, _, _)| key)
                .collect();
            if !found.is_empty() {
                post.send(Message::Marked(found));
            }
        });
    }

    fn marker_candidates(
        &self,
        manifest: &ExtensionManifest,
    ) -> Vec<(SlotKey, PathBuf, Vec<String>)> {
        let markers: Vec<String> = manifest
            .activation
            .iter()
            .filter_map(|activation| match activation {
                Activation::WorkspaceContains(file) => Some(file.clone()),
                Activation::Startup | Activation::EnvironmentOpened => None,
            })
            .collect();
        if markers.is_empty() {
            return Vec::new();
        }
        let local = self
            .world
            .places
            .iter()
            .filter(|place| place.host.is_local());
        local
            .flat_map(|place| place.groups.iter().map(move |group| (place, &group.root)))
            .filter(|(_, root)| {
                !self
                    .marked
                    .contains(&(manifest.id.clone(), (*root).clone()))
            })
            .filter_map(|(place, root)| {
                let key = slot_key(manifest, Some(&place.name))?;
                Some((key, root.clone(), markers.clone()))
            })
            .collect()
    }

    pub(super) fn reconcile(&mut self, now: Instant, reach: Reach) -> bool {
        let unreachable: Vec<SlotKey> = self
            .slots
            .keys()
            .filter(|key| !self.can_run(key))
            .cloned()
            .collect();
        let mut changed = !unreachable.is_empty();
        for key in &unreachable {
            self.stop(key);
        }
        for slot in self.slots.values_mut() {
            if let Slot::Resting { until, deferred } = slot {
                if *until <= now {
                    *slot = Slot::Waiting(std::mem::take(deferred));
                }
            }
        }
        let missing: Vec<SlotKey> = self
            .wanted
            .iter()
            .filter(|key| {
                !self.slots.contains_key(key)
                    && self.manifest(&key.extension).is_some()
                    && self.can_run(key)
            })
            .cloned()
            .collect();
        for key in missing {
            self.slots.insert(key, Slot::Waiting(Vec::new()));
        }
        let waiting: Vec<SlotKey> = self
            .slots
            .iter()
            .filter(|(_, slot)| matches!(slot, Slot::Waiting(_)))
            .map(|(key, _)| key.clone())
            .collect();
        for key in waiting {
            if let Some(Slot::Waiting(deferred)) = self.slots.remove(&key) {
                self.begin(key, deferred, reach);
                changed = true;
            }
        }
        for key in std::mem::take(&mut self.installs) {
            self.begin_install(key, reach);
            changed = true;
        }
        changed
    }

    fn next_run(&mut self) -> RunId {
        self.last_run = RunId(self.last_run.0.wrapping_add(1));
        self.last_run
    }

    fn launch(&self, key: &SlotKey, reach: Reach) -> Option<Result<Launch, Failure>> {
        let dir = self.dir.clone()?;
        let record = self.record(&key.extension)?;
        let place: Option<&Place> = match &key.environment {
            Some(name) => Some(self.world.place(name)?),
            None => None,
        };
        let site = match place.filter(|place| !place.host.is_local()) {
            None => Site::Here,
            Some(place) => match reach(place) {
                Some(reply) => Site::Away(reply),
                None => return Some(Err(Failure::from(NOT_CONNECTED.to_owned()))),
            },
        };
        Some(Ok(Launch {
            dir,
            entry: record.entry.clone(),
            entries: self.entries.clone(),
            runtimes: self.runtimes.clone(),
            site,
            log: record.log.clone(),
        }))
    }

    fn begin(&mut self, key: SlotKey, deferred: Deferred, reach: Reach) {
        let Some(program) = self.manifest(&key.extension).and_then(|manifest| {
            manifest
                .program
                .as_ref()
                .map(|p| (p.placement, manifest.api))
        }) else {
            return;
        };
        let (placement, api) = program;
        let launch = match self.launch(&key, reach) {
            Some(Ok(launch)) => launch,
            Some(Err(failure)) => {
                self.slots.insert(key, Slot::Failed(failure));
                return;
            }
            None => return,
        };
        let environment = key
            .environment
            .as_ref()
            .and_then(|name| self.world.place(name))
            .and_then(|place| super::wire::environment_info(place, api));
        let params = InitializeParams {
            app: AppInfo {
                name: krad_store::APP_NAME.to_owned(),
                version: env!("CARGO_PKG_VERSION").to_owned(),
            },
            api: CURRENT_API,
            placement,
            extension_folder: PathBuf::new(),
            environment,
            features: FEATURES.into_iter().collect(),
        };
        let run = self.next_run();
        let job = Job {
            starter: Arc::clone(&self.starter),
            launch,
            params,
            post: self.post.clone(),
            key: key.clone(),
            run,
        };
        self.slots.insert(key, Slot::Starting { run, deferred });
        in_background(move || job.run());
    }

    pub(super) fn spawned(&mut self, key: &SlotKey, run: RunId, program: Program) {
        match self.slots.get_mut(key) {
            Some(slot) if slot.run() == Some(run) => {
                if let Slot::Starting { deferred, .. } = slot {
                    *slot = Slot::Initializing {
                        run,
                        program,
                        deferred: std::mem::take(deferred),
                    };
                }
            }
            _ => drop_away(program),
        }
    }

    pub(super) fn ready(&mut self, key: &SlotKey, run: RunId) {
        if self.slots.get(key).and_then(Slot::run) != Some(run) {
            return;
        }
        let Some(Slot::Initializing {
            program, deferred, ..
        }) = self.slots.remove(key)
        else {
            return;
        };
        let connection = program.connection.clone();
        self.slots
            .insert(key.clone(), Slot::Running { run, program });
        for work in deferred {
            self.carry_out(key, connection.clone(), work);
        }
        self.render_views(key);
    }

    pub(super) fn refused(&mut self, key: &SlotKey, run: RunId, failure: Failure) {
        if self.slots.get(key).and_then(Slot::run) != Some(run) {
            return;
        }
        let message = format!("{} {RETRY_HINT}", failure.message);
        let deferred = self.slots.get_mut(key).map(Slot::take_deferred);
        refuse_all(deferred.unwrap_or_default(), &message);
        self.stop(key);
        self.fail_views(key, &message);
        self.toast(&key.extension, Tone::Error, message);
        self.slots.insert(key.clone(), Slot::Failed(failure));
    }

    pub(super) fn stopped(&mut self, key: &SlotKey, now: Instant) {
        let Some((program, deferred)) = self.release(key) else {
            return;
        };
        let ran_for = program.ran_for();
        drop_away(program);
        let policy = self.restarts.entry(key.clone()).or_default();
        let slot = if let Some(delay) = policy.after_crash(ran_for) {
            Slot::Resting {
                until: now + delay,
                deferred,
            }
        } else {
            let message = format!("{GAVE_UP} {RETRY_HINT}");
            refuse_all(deferred, &message);
            self.fail_views(key, &message);
            self.toast(&key.extension, Tone::Error, message);
            Slot::Failed(Failure::from(GAVE_UP.to_owned()))
        };
        self.slots.insert(key.clone(), slot);
    }

    fn release(&mut self, key: &SlotKey) -> Option<(Program, Deferred)> {
        let slot = self.slots.remove(key)?;
        self.subscriptions.remove(key);
        self.titlebar.forget(key);
        self.toasted.remove(key);
        self.views_lost(key);
        self.questions.forget(key);
        self.terminals.forget(key);
        self.effects.push(Effect::Stopped(key.clone()));
        self.sync_code_host_watch();
        slot.into_program()
    }

    pub(super) fn stop(&mut self, key: &SlotKey) {
        if let Some((program, _)) = self.release(key) {
            drop_away(program);
        }
    }

    pub(crate) fn stop_all(&mut self) {
        for key in self.slots.keys().cloned().collect::<Vec<_>>() {
            self.stop(&key);
        }
    }

    pub(crate) fn shut_down(&mut self) -> Vec<Program> {
        self.wanted.clear();
        self.records.clear();
        self.views.clear();
        self.slots
            .drain()
            .filter_map(|(_, slot)| slot.into_program())
            .map(|(program, _)| program)
            .collect()
    }

    fn failed(&self, id: &ExtensionId) -> Vec<SlotKey> {
        self.slots
            .iter()
            .filter(|(key, slot)| key.extension == *id && matches!(slot, Slot::Failed(_)))
            .map(|(key, _)| key.clone())
            .collect()
    }

    pub(crate) fn retry(&mut self, id: &ExtensionId) {
        for key in self.failed(id) {
            self.restarts.insert(key.clone(), RestartPolicy::default());
            self.slots.insert(key, Slot::Waiting(Vec::new()));
        }
        if self
            .record(id)
            .is_some_and(|record| problem_of(record).is_some())
        {
            self.is_stale = true;
        }
    }

    pub(crate) fn install_runtime(&mut self, id: &ExtensionId) {
        let wanting = self.failed(id);
        self.installs.extend(wanting);
    }

    fn begin_install(&mut self, key: SlotKey, reach: Reach) {
        let Some(Slot::Failed(failure)) = self.slots.get(&key) else {
            return;
        };
        let failure = failure.clone();
        let Some(runtime) = failure.runtime.clone() else {
            return;
        };
        let Some(Ok(launch)) = self.launch(&key, reach) else {
            return;
        };
        let run = self.next_run();
        self.slots
            .insert(key.clone(), Slot::Installing { run, failure });
        let (starter, post) = (Arc::clone(&self.starter), self.post.clone());
        in_background(move || {
            let result = starter.install(launch, &runtime);
            post.send(Message::Installed { key, run, result });
        });
    }

    pub(super) fn installed(&mut self, key: &SlotKey, run: RunId, result: Result<(), Failure>) {
        if self.slots.get(key).and_then(Slot::run) != Some(run) {
            return;
        }
        let Some(Slot::Installing { failure, .. }) = self.slots.remove(key) else {
            return;
        };
        let slot = match result {
            Ok(()) => Slot::Waiting(Vec::new()),
            Err(problem) => Slot::Failed(Failure {
                message: format!("{} {}", failure.message, problem.message),
                runtime: failure.runtime,
            }),
        };
        self.slots.insert(key.clone(), slot);
    }

    pub(crate) fn status(&self, id: &ExtensionId) -> Status {
        let Some(record) = self.record(id) else {
            return Status::default();
        };
        let mut activities: Vec<Activity> = self
            .slots
            .iter()
            .filter(|(key, _)| key.extension == *id)
            .map(|(key, slot)| Activity {
                place: key.environment.as_ref().map(|name| {
                    self.world
                        .place(name)
                        .map_or_else(|| name.as_str().to_owned(), |place| place.title.clone())
                }),
                phase: phase_of(slot),
            })
            .collect();
        activities.sort_by(|a, b| a.place.cmp(&b.place));
        Status {
            problem: problem_of(record),
            has_program: matches!(record.state, State::Program { .. }),
            activities,
            log: shown_log(record),
            shortcuts: Vec::new(),
        }
    }
}

fn problem_of(record: &Record) -> Option<String> {
    match &record.state {
        State::Problem(problem) => Some(problem.clone()),
        State::Changed { .. } => Some(FILES_CHANGED.to_owned()),
        State::Program { .. } | State::NoProgram => None,
    }
}

fn shown_log(record: &Record) -> Vec<String> {
    let mut lines = record.log.lines();
    let older = lines.len().saturating_sub(SHOWN_LOG_LINES);
    lines.split_off(older)
}

fn phase_of(slot: &Slot) -> Phase {
    match slot {
        Slot::Waiting(_) | Slot::Starting { .. } | Slot::Initializing { .. } => Phase::Starting,
        Slot::Running { .. } => Phase::Running,
        Slot::Resting { .. } => Phase::Restarting,
        Slot::Installing { .. } => Phase::Installing,
        Slot::Failed(failure) => Phase::Failed {
            message: failure.message.clone(),
            can_install: failure.runtime.is_some(),
        },
    }
}
