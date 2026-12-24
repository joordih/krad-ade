mod activation;
use super::{Action, Query, Update};
pub(crate) use activation::can_activate;
use krad_client::InProcess;
use krad_domain::{AgentPreset, EnvironmentData, LaunchIntent, NodeKind, SessionId};
use krad_protocol::{AgentRef, Command, Reply, Scope, TerminalCommand, WriteBy};
use krad_runtime::{RuntimeHandle, TerminalWatch};
use std::path::PathBuf;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(3);
const HISTORY: usize = 512;
const UNAVAILABLE: &str = "Select a connected shell in this project.";
const STOPPED: &str = "The terminal has stopped.";
const ATTACHED: &str = "The terminal is already running.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) host: krad_domain::Host,
    pub(crate) key: AgentRef,
    pub(crate) session: SessionId,
    pub(crate) root: PathBuf,
}

impl Target {
    pub(crate) fn valid(&self, env: &EnvironmentData) -> bool {
        let id = self.key.terminal;
        if env.name != self.key.environment
            || env.host != self.host
            || !matches!(
                self.host,
                krad_domain::Host::Local
                    | krad_domain::Host::Ssh { .. }
                    | krad_domain::Host::Wsl { .. }
            )
            || !krad_domain::is_rooted(&self.root)
        {
            return false;
        }
        let Some(session) = env.session(self.session) else {
            return false;
        };
        let Some(group) = env.group_of(id) else {
            return false;
        };
        session.cloud.is_none()
            && session.group == Some(group.id)
            && env.session_of(id) == Some(self.session)
            && group.root == self.root
            && env.nodes.iter().any(|node| {
                node.id == id
                    && node.kind == NodeKind::Terminal
                    && node.cloud.is_none()
                    && node.harness.is_none()
                    && node.resume.is_none()
            })
            && (!self.host.is_local() || self.root.is_dir())
    }

    pub(crate) fn connected(&self, snapshot: &krad_protocol::Snapshot) -> bool {
        self.host.is_local()
            || snapshot.hosts.hosts.iter().any(|entry| {
                entry.environment == self.key.environment && entry.state.is_connected()
            })
    }

    fn process(&self, handle: &RuntimeHandle) -> Result<Process, String> {
        self.inspect(handle, None)
    }

    fn inspect(
        &self,
        handle: &RuntimeHandle,
        opening: Option<(&std::path::Path, &mut activation::Pending)>,
    ) -> Result<Process, String> {
        let snapshot = handle
            .snapshot(Scope::Runtime)
            .wait_timeout(TIMEOUT)
            .map_err(|error| error.to_string())?;
        if !self.connected(&snapshot) {
            return Err(UNAVAILABLE.into());
        }
        let env = snapshot
            .environments
            .iter()
            .find(|env| self.valid(env))
            .ok_or(UNAVAILABLE)?;
        if snapshot
            .terminals
            .iter()
            .any(|item| item.terminal == self.key && item.run.is_running())
        {
            if let Some((dir, pending)) = opening.filter(|_| self.host.is_local()) {
                let group = env.group_of(self.key.terminal).ok_or(UNAVAILABLE)?;
                *pending =
                    activation::Pending::start(self, dir, group.activation, &snapshot.settings);
            }
            return Ok(Process::Running);
        }
        let cwd = env
            .meta
            .get(&self.key.terminal)
            .map(|meta| PathBuf::from(&meta.cwd));
        Ok(Process::Idle(cwd))
    }

    fn launch_directory(&self, cwd: Option<PathBuf>) -> PathBuf {
        if !self.host.is_local() {
            return self.root.clone();
        }
        cwd.filter(|path| {
            #[cfg(windows)]
            {
                use std::path::{Component, Prefix};
                if !matches!(path.components().next(),Some(Component::Prefix(prefix)) if matches!(prefix.kind(),Prefix::Disk(_) | Prefix::VerbatimDisk(_))) {
                    return false;
                }
            }
            path.is_absolute() && krad_domain::parse_wsl_path(path).is_none()
        })
            .and_then(|path| path.canonicalize().ok())
            .filter(|path| {
                path.is_dir()
                    && self
                        .root
                        .canonicalize()
                        .is_ok_and(|root| path.starts_with(root))
            })
            .unwrap_or_else(|| self.root.clone())
    }

    fn command(&self, process: Process, action: Action) -> Result<TerminalCommand, String> {
        let terminal = self.key.clone();
        match (process, action) {
            (Process::Running, Action::Start) => Err(ATTACHED.into()),
            (Process::Idle(cwd), Action::Start) => Ok(TerminalCommand::Open {
                terminal,
                intent: LaunchIntent::Preset {
                    preset: AgentPreset::Shell,
                },
                cwd: Some(self.launch_directory(cwd)),
            }),
            (Process::Running, Action::Write(bytes)) => Ok(TerminalCommand::Write {
                terminal,
                bytes,
                by: WriteBy::User,
            }),
            (Process::Running, Action::Resize(size)) => {
                Ok(TerminalCommand::Resize { terminal, size })
            }
            (Process::Idle(_), _) | (_, Action::Key(_) | Action::Profile(_)) => Err(STOPPED.into()),
        }
    }
}

enum Process {
    Running,
    Idle(Option<PathBuf>),
}

pub(crate) struct Watch {
    query: Query,
    handle: RuntimeHandle,
    stream: Option<TerminalWatch>,
    activation: activation::Pending,
}

impl Drop for Watch {
    fn drop(&mut self) {
        if let Some(stream) = self.stream.take() {
            self.handle
                .unwatch_terminal(self.query.target.key.clone(), stream.id);
        }
    }
}

pub(crate) fn start(client: &InProcess, query: Query) -> Option<Watch> {
    let mut watch = Watch {
        query,
        handle: client.handle().clone(),
        stream: None,
        activation: activation::Pending::default(),
    };
    match watch.attach(false) {
        Ok(()) => Some(watch),
        Err(message) => {
            let _ = watch.send(Update::Error(message));
            None
        }
    }
}

impl Watch {
    fn send(&self, update: Update) -> Result<(), String> {
        self.query
            .output
            .send(update)
            .map_err(|_| STOPPED.to_owned())?;
        if let Some(wake) = &self.query.wake {
            wake();
        }
        Ok(())
    }

    fn attach(&mut self, opening: bool) -> Result<(), String> {
        let target = &self.query.target;
        let setup = self
            .query
            .profile_dir
            .as_deref()
            .filter(|_| opening)
            .map(|dir| (dir, &mut self.activation));
        if matches!(target.inspect(&self.handle, setup)?, Process::Idle(_)) {
            return self.send(Update::Idle);
        }
        self.subscribe()?;
        drop(self.handle.take_launched_view(&self.query.target.key));
        self.send(Update::Running)?;
        self.refresh()
    }

    fn subscribe(&mut self) -> Result<(), String> {
        let key = &self.query.target.key;
        let watch = self
            .handle
            .watch_terminal(key.clone())
            .wait_timeout(TIMEOUT)
            .map_err(|error| error.to_string())?
            .ok_or(STOPPED)?;
        self.stream = Some(watch);
        Ok(())
    }

    #[cfg(all(test, unix))]
    pub(super) fn drop_subscription(&self) {
        if let Some(stream) = &self.stream {
            self.handle
                .unwatch_terminal(self.query.target.key.clone(), stream.id);
        }
    }

    fn refresh(&self) -> Result<(), String> {
        let lines = self
            .handle
            .terminal_tail(self.query.target.key.clone(), HISTORY)
            .wait_timeout(TIMEOUT)
            .map_err(|error| error.to_string())?
            .ok_or(STOPPED)?;
        self.send(Update::Lines(lines))
    }

    pub(crate) fn prepare(&self, action: Action) -> Result<TerminalCommand, String> {
        let target = &self.query.target;
        let process = if self.query.target.host.is_local() && matches!(action, Action::Resize(_)) {
            if self.stream.is_none() {
                return Err(STOPPED.into());
            }
            Process::Running
        } else {
            target.process(&self.handle)?
        };
        target.command(process, action)
    }

    fn act(&mut self, action: Action) -> Result<(), String> {
        if let Action::Profile(profile) = action {
            let target = &self.query.target;
            if !target.host.is_local() || krad_domain::parse_wsl_path(&target.root).is_some() {
                return Err(UNAVAILABLE.into());
            }
            let Process::Idle(cwd) = target.process(&self.handle)? else {
                return Err(ATTACHED.into());
            };
            let launch = profile.launch(target.launch_directory(cwd))?;
            drop(self.handle.open_terminal(target.key.clone(), launch));
            return self.attach(activation::supported(
                std::path::Path::new(profile.name()),
                &target.root,
            ));
        }
        let command = self.prepare(action)?;
        let opening = matches!(command, TerminalCommand::Open { .. });
        match self
            .handle
            .send(self.handle.next_request(), Command::Terminal(command))
            .wait_timeout(TIMEOUT)
            .map_err(|error| error.to_string())?
        {
            Reply::Refused { message, .. } => Err(message),
            Reply::Accepted if opening => self.attach(true),
            Reply::Accepted => Ok(()),
        }
    }

    fn drain_input(&mut self) -> Result<bool, String> {
        const MAX_ACTIONS: usize = 32;
        let mut checked = false;
        let mut resized = false;
        for _ in 0..MAX_ACTIONS {
            match self.query.input.try_recv() {
                Ok(Action::Key(key)) => {
                    self.activation.cancel();
                    if !checked {
                        if self.stream.is_none()
                            || !matches!(self.query.target.process(&self.handle)?, Process::Running)
                        {
                            return Err(STOPPED.into());
                        }
                        checked = true;
                    }
                    self.handle
                        .act_on_terminal(self.query.target.key.clone(), key);
                }
                Ok(action) => {
                    if matches!(action, Action::Write(_)) {
                        self.activation.cancel();
                    }
                    resized |= matches!(action, Action::Resize(_));
                    self.act(action)?;
                }
                Err(TryRecvError::Disconnected) => return Ok(true),
                Err(TryRecvError::Empty) => break,
            }
        }
        if resized {
            self.refresh()?;
        }
        Ok(false)
    }

    fn step(&mut self) -> Result<bool, String> {
        if let Ok(reply) = self.query.history_request.try_recv() {
            let history = self
                .handle
                .terminal_lines(self.query.target.key.clone(), usize::MAX)
                .wait_timeout(TIMEOUT)
                .map_err(|error| error.to_string())
                .and_then(|lines| lines.map(Into::into).ok_or_else(|| STOPPED.to_owned()));
            let _ = reply.send(history);
        }
        if self.drain_input()? {
            return Ok(true);
        }
        let Some(stream) = &self.stream else {
            return Ok(false);
        };
        match stream.bytes.try_recv() {
            Ok(_) => {
                for _ in stream.bytes.try_iter().take(256) {}
                self.refresh()?;
            }
            Err(TryRecvError::Disconnected) => {
                self.activation.cancel();
                self.stream = None;
                if !matches!(self.query.target.process(&self.handle)?, Process::Running) {
                    return Err(STOPPED.into());
                }
                self.subscribe()?;
                self.refresh()?;
            }
            Err(TryRecvError::Empty) => {}
        }
        if let Some(bytes) = self.activation.take() {
            self.handle.write_terminal(
                self.query.target.key.clone(),
                bytes,
                WriteBy::AppOnUntouchedPrompt,
            );
        }
        Ok(false)
    }

    pub(crate) fn done(&mut self, _client: &InProcess) -> bool {
        match self.step() {
            Ok(done) => done,
            Err(message) => {
                let _ = self.send(Update::Error(message));
                true
            }
        }
    }
}

#[test]
fn idle_shell_uses_only_existing_project_directories() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).canonicalize()?;
    let target = Target {
        host: krad_domain::Host::Local,
        key: AgentRef {
            environment: krad_domain::EnvironmentName::new("workspace".into()),
            terminal: krad_domain::TerminalId(1),
        },
        root: root.clone(),
        session: SessionId(1),
    };
    for path in [
        root.parent().map(PathBuf::from),
        Some(root.join("Cargo.toml")),
        Some(root.join("missing-directory")),
        Some(PathBuf::from("src")),
        None,
    ] {
        assert_eq!(target.launch_directory(path), root);
    }
    assert!(target
        .command(Process::Idle(None), Action::Write(vec![1]))
        .is_err());
    assert!(target.command(Process::Running, Action::Start).is_err());
    Ok(())
}
