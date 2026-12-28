use super::records::FILES_CHANGED;
use super::{LinkReply, Message, Post, RunId, SlotKey};
use futures::channel::mpsc;
use futures::executor::block_on;
use futures::StreamExt as _;
use krad_domain::{ExtensionEntry, HostPlatform, ServerRuntimeId, ServerRuntimePaths};
use krad_extensions::api::protocol::{InitializeParams, SettingsChanged, SettingsValues};
use krad_extensions::program::{
    initialize, ExtensionProcess, ProgramConnection, ProgramError, ProgramEvent, ProgramLog,
};
use krad_extensions::{inspect, trusted_manifest_folders, ExtensionError, LanguageTools};
use krad_host::HostLink;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Failure {
    pub(super) message: String,
    pub(super) runtime: Option<ServerRuntimeId>,
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self {
            message,
            runtime: None,
        }
    }
}

impl From<ExtensionError> for Failure {
    fn from(error: ExtensionError) -> Self {
        Self {
            message: error.to_string(),
            runtime: match error {
                ExtensionError::MissingServerRuntime(runtime) => Some(runtime),
                _ => None,
            },
        }
    }
}

pub(crate) struct Program {
    pub(super) connection: ProgramConnection,
    pub(super) started: Instant,
    pub(super) process: Option<ExtensionProcess>,
}

impl Program {
    pub(super) fn ran_for(&self) -> Duration {
        self.process
            .as_ref()
            .map_or_else(|| self.started.elapsed(), ExtensionProcess::ran_for)
    }
}

pub(super) struct Started {
    pub(super) program: Program,
    pub(super) events: mpsc::Receiver<ProgramEvent>,
    pub(super) folder: PathBuf,
}

pub(super) enum Site {
    Here,
    Away(LinkReply),
}

impl Site {
    fn open(self) -> Result<HostLink, Failure> {
        match self {
            Self::Here => Ok(HostLink::Local),
            Self::Away(reply) => reply
                .recv()
                .map_err(|_| Failure::from(super::NOT_CONNECTED.to_owned()))?
                .map_err(Failure::from),
        }
    }
}

pub(super) struct Launch {
    pub(super) dir: PathBuf,
    pub(super) entry: ExtensionEntry,
    pub(super) entries: Vec<ExtensionEntry>,
    pub(super) runtimes: ServerRuntimePaths,
    pub(super) site: Site,
    pub(super) log: ProgramLog,
}

impl Launch {
    fn tools(&self) -> Result<LanguageTools, Failure> {
        let folders = trusted_manifest_folders(&self.dir, &self.entries);
        LanguageTools::load(&self.dir, &folders).map_err(Failure::from)
    }
}

pub(super) trait Start: Send + Sync {
    fn start(&self, launch: Launch) -> Result<Started, Failure>;

    fn install(&self, launch: Launch, runtime: &ServerRuntimeId) -> Result<(), Failure>;
}

pub(super) struct Programs;

fn platform(link: &HostLink) -> Option<HostPlatform> {
    match link {
        HostLink::Local => None,
        HostLink::Remote(host) => host.platform(),
    }
}

impl Start for Programs {
    fn start(&self, launch: Launch) -> Result<Started, Failure> {
        let program = inspect(&launch.dir, launch.entry.clone())?
            .trusted()
            .and_then(|trusted| trusted.program())
            .ok_or_else(|| Failure::from(FILES_CHANGED.to_owned()))?;
        let tools = launch.tools()?;
        let link = launch.site.open()?;
        let site = tools
            .program_site(&link, platform(&link), &program, &launch.runtimes)
            .map_err(|error| {
                let mut failure = Failure::from(error);
                if let Some(runtime) = &failure.runtime {
                    let name = tools.server_runtime_name(runtime);
                    failure.message = format!("{name} is needed but was not found.");
                }
                failure
            })?;
        let (process, events) =
            ExtensionProcess::start_on(&link, &site.launch, &site.folder, launch.log)
                .map_err(|error| Failure::from(error.to_string()))?;
        Ok(Started {
            program: Program {
                connection: process.connection.clone(),
                started: Instant::now(),
                process: Some(process),
            },
            events,
            folder: site.folder,
        })
    }

    fn install(&self, launch: Launch, runtime: &ServerRuntimeId) -> Result<(), Failure> {
        let tools = launch.tools()?;
        let link = launch.site.open()?;
        tools
            .install_server_runtime_on(&link, platform(&link), runtime, &launch.runtimes)
            .map_err(Failure::from)
    }
}

fn forward(mut events: mpsc::Receiver<ProgramEvent>, post: &Post, key: &SlotKey, run: RunId) {
    while let Some(event) = block_on(events.next()) {
        let message = Message::Program {
            key: key.clone(),
            run,
            event,
        };
        if !post.send(message) {
            return;
        }
    }
}

pub(super) struct Job {
    pub(super) starter: Arc<dyn Start>,
    pub(super) launch: Launch,
    pub(super) params: InitializeParams,
    pub(super) post: Post,
    pub(super) key: SlotKey,
    pub(super) run: RunId,
}

impl Job {
    #[tracing::instrument(skip_all, fields(extension = %self.key.extension))]
    pub(super) fn run(self) {
        let Self {
            starter,
            launch,
            mut params,
            post,
            key,
            run,
        } = self;
        let refuse = |failure: Failure| {
            tracing::warn!("extension program could not start");
            post.send(Message::Refused {
                key: key.clone(),
                run,
                failure,
            });
        };
        let started = match starter.start(launch) {
            Ok(started) => started,
            Err(failure) => return refuse(failure),
        };
        let connection = started.program.connection.clone();
        params.extension_folder = started.folder;
        let is_received = post.send(Message::Spawned {
            key: key.clone(),
            run,
            program: started.program,
        });
        if !is_received {
            return;
        }
        let (forwarded, events) = (post.clone(), started.events);
        let forwarded_key = key.clone();
        super::in_background(move || forward(events, &forwarded, &forwarded_key, run));
        match block_on(initialize(&connection, &params)) {
            Ok(_) => {
                post.send(Message::Ready { key, run });
            }
            Err(ProgramError::Stopped) => {}
            Err(error) => refuse(Failure::from(error.to_string())),
        }
    }
}

pub(super) fn announce_values(connection: &ProgramConnection, values: &SettingsValues) {
    if let Err(error) = connection.notify::<SettingsChanged>(values) {
        tracing::debug!(%error, "settings change not delivered");
    }
}
