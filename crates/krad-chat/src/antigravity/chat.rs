use krad_domain::{ChatEvent, Prompt};
use serde::Serialize;
use std::io::{self, BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use super::catalog::antigravity_models;
use super::events::{Line, Translator};
use super::launch::Launch;
use crate::control::{Catalog, LiveEvent, ModelOffer};
use crate::exit::closing_event;
use crate::instructions::with_instructions;
use crate::live::{keep_stderr_tail, LiveConfig, LiveHarness, LiveSession, Order};
use crate::mention::{served_image, served_path};
use crate::process::harness_command;
use crate::rewind::ResumeCut;

const USER_EVENT: &str = "user";
const LINE_BREAK: &str = "\n";

#[derive(Serialize)]
struct UserMessage<'a> {
    content: &'a str,
}

#[derive(Serialize)]
struct UserLine<'a> {
    event: &'static str,
    message: UserMessage<'a>,
}

fn user_line(text: &str) -> serde_json::Result<String> {
    serde_json::to_string(&UserLine {
        event: USER_EVENT,
        message: UserMessage { content: text },
    })
}

enum Inbound {
    Order(Order),
    Line { run: u64, line: String },
    Exited { run: u64 },
    Models(Catalog),
    Stop,
}

pub(crate) struct AntigravityChat {
    orders: Sender<Inbound>,
    running: Arc<AtomicBool>,
}

impl LiveHarness for AntigravityChat {
    fn order(&self, order: Order) {
        self.orders.send(Inbound::Order(order)).unwrap_or_default();
    }

    fn is_alive(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    fn stop(&self) {
        self.orders.send(Inbound::Stop).unwrap_or_default();
    }
}

struct Running {
    run: u64,
    child: Child,
    stdin: ChildStdin,
    stderr: Arc<Mutex<String>>,
}

impl Running {
    fn kill(mut self) {
        self.child.kill().unwrap_or_default();
        self.child.wait().map_or_default(drop);
    }

    fn finish(mut self) -> (Option<ExitStatus>, String) {
        let status = self.child.wait().ok();
        let stderr = self
            .stderr
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        (status, stderr)
    }
}

struct Worker<S> {
    config: LiveConfig,
    sink: S,
    inbound: Sender<Inbound>,
    launch: Launch,
    translator: Translator,
    running: Option<Running>,
    next_run: u64,
    pending: usize,
    stale: bool,
    instructions: Option<String>,
    models: Option<Vec<ModelOffer>>,
    waiting: Vec<Prompt>,
}

const fn opened_conversation(session: &LiveSession) -> Option<&krad_domain::ResumeId> {
    match session {
        LiveSession::Resume(id) | LiveSession::Cut(ResumeCut { from: id, .. }) => Some(id),
        LiveSession::Start(_) | LiveSession::Fork(_) => None,
    }
}

#[derive(Clone, Debug)]
pub struct AntigravityConfig {
    pub live: LiveConfig,
    pub trusted_commands: Vec<String>,
}

pub(crate) fn spawn_antigravity(
    AntigravityConfig {
        live: config,
        trusted_commands,
    }: AntigravityConfig,
    session: &LiveSession,
    sink: impl FnMut(LiveEvent) + Send + 'static,
) -> AntigravityChat {
    let (orders, inbox) = channel();
    let running = Arc::new(AtomicBool::new(true));
    let alive = Arc::clone(&running);
    let conversation = opened_conversation(session).map(|id| id.as_str().to_owned());
    let resumed = session.continues_conversation();
    let inbound = orders.clone();
    thread::spawn(move || {
        let mut worker = Worker {
            launch: Launch {
                model: config.model.as_ref().map(|model| model.as_str().to_owned()),
                effort: config.effort,
                mode: config.permission_mode,
                conversation: None,
                trusted: trusted_commands,
            },
            translator: Translator::new(conversation),
            running: None,
            next_run: 0,
            pending: 0,
            stale: false,
            instructions: config.system_prompt.clone().filter(|_| !resumed),
            models: None,
            waiting: Vec::new(),
            inbound,
            config,
            sink,
        };
        worker.run(&inbox);
        alive.store(false, Ordering::SeqCst);
    });
    AntigravityChat { orders, running }
}

impl<S: FnMut(LiveEvent)> Worker<S> {
    fn emit(&mut self, event: ChatEvent) {
        (self.sink)(LiveEvent::Chat(event));
    }

    fn list_models(&self) {
        let runner = self.config.runner.clone();
        let cwd = self.config.cwd.clone();
        let inbound = self.inbound.clone();
        thread::spawn(move || {
            let models = antigravity_models(&runner, &cwd).unwrap_or_else(|error| {
                tracing::debug!(%error, "agy did not list its models");
                Vec::new()
            });
            let catalog = Catalog {
                models,
                ..Catalog::default()
            };
            inbound.send(Inbound::Models(catalog)).unwrap_or_default();
        });
    }

    #[tracing::instrument(skip_all, fields(run = self.next_run))]
    fn start(&mut self) -> io::Result<()> {
        let models = self.models.as_deref().unwrap_or_default();
        let launch = Launch {
            conversation: self.translator.conversation().map(str::to_owned),
            ..self.launch.fitted_to(models)
        };
        let mut child = harness_command(
            &self.config.runner,
            &self.config.cwd,
            &launch.args().map_err(io::Error::other)?,
            &self.config.bus_vars.0,
        )?
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
        let missing = || io::Error::other("agy started without its pipes");
        let stdin = child.stdin.take().ok_or_else(missing)?;
        let stdout = child.stdout.take().ok_or_else(missing)?;
        let stderr_tail = Arc::new(Mutex::new(String::new()));
        if let Some(stderr) = child.stderr.take() {
            let tail = Arc::clone(&stderr_tail);
            thread::spawn(move || keep_stderr_tail(stderr, &tail));
        }
        let run = self.next_run;
        self.next_run += 1;
        let inbound = self.inbound.clone();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if inbound.send(Inbound::Line { run, line }).is_err() {
                    return;
                }
            }
            inbound.send(Inbound::Exited { run }).unwrap_or_default();
        });
        tracing::info!("agy started");
        self.running = Some(Running {
            run,
            child,
            stdin,
            stderr: stderr_tail,
        });
        self.stale = false;
        Ok(())
    }

    fn prompt_text(&self, prompt: &Prompt) -> io::Result<String> {
        let runner = &self.config.runner;
        let text = prompt.text_with_paths(|path| served_path(runner, path));
        let images = prompt
            .images()
            .map(|image| served_image(runner, image))
            .collect::<io::Result<Vec<String>>>()?;
        Ok(std::iter::once(text)
            .chain(images)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(LINE_BREAK))
    }

    fn send(&mut self, prompt: &Prompt) -> io::Result<()> {
        let text = with_instructions(self.instructions.as_deref(), &self.prompt_text(prompt)?);
        let line = user_line(&text).map_err(io::Error::other)?;
        if self.stale && self.pending == 0 {
            if let Some(running) = self.running.take() {
                running.kill();
            }
        }
        if self.running.is_none() {
            self.start()?;
        }
        let Some(running) = self.running.as_mut() else {
            return Ok(());
        };
        writeln!(running.stdin, "{line}")?;
        running.stdin.flush()?;
        self.instructions = None;
        self.pending += 1;
        self.emit(ChatEvent::TurnStarted);
        Ok(())
    }

    fn send_or_report(&mut self, prompt: &Prompt) {
        if let Err(error) = self.send(prompt) {
            self.emit(ChatEvent::Error(error.to_string()));
        }
    }

    fn interrupt(&mut self) {
        self.waiting.clear();
        if let Some(running) = self.running.take() {
            running.kill();
        }
        self.pending = 0;
        self.emit(ChatEvent::Done);
    }

    fn handle(&mut self, order: Order) {
        match order {
            Order::Send(prompt) if self.models.is_none() => self.waiting.push(prompt),
            Order::Send(prompt) => self.send_or_report(&prompt),
            Order::Interrupt => self.interrupt(),
            Order::Model(model) => {
                self.launch.model = Some(model.as_str().to_owned());
                self.stale = true;
                self.emit(ChatEvent::Model(model.as_str().to_owned()));
            }
            Order::Effort(effort) => {
                self.launch.effort = Some(effort);
                self.stale = true;
            }
            Order::Mode(mode) => {
                self.launch.mode = Some(mode);
                self.stale = true;
                self.emit(ChatEvent::PermissionMode(mode));
            }
            Order::Answer(..) | Order::Rewind(_) | Order::Acp(_) => {}
        }
    }

    fn line(&mut self, run: u64, line: &str) {
        if self.running.as_ref().map(|running| running.run) != Some(run) {
            return;
        }
        let parsed = match serde_json::from_str::<Line>(line) {
            Ok(parsed) => parsed,
            Err(error) => return tracing::trace!(%error, "agy printed a line that is not an event"),
        };
        for event in self.translator.translate(parsed) {
            if matches!(
                event,
                LiveEvent::Chat(ChatEvent::Done | ChatEvent::Error(_))
            ) {
                self.pending = self.pending.saturating_sub(1);
            }
            (self.sink)(event);
        }
    }

    fn exited(&mut self, run: u64) {
        if self.running.as_ref().map(|running| running.run) != Some(run) {
            return;
        }
        let Some(running) = self.running.take() else {
            return;
        };
        let (status, stderr) = running.finish();
        let closed = self.pending == 0;
        self.pending = 0;
        if let Some(event) = closing_event(
            closed,
            false,
            status.and_then(|status| status.code()),
            status.is_some_and(|status| status.success()),
            &stderr,
        ) {
            self.emit(event);
        }
    }

    fn run(&mut self, inbox: &Receiver<Inbound>) {
        self.list_models();
        if let Some(mode) = self.launch.mode {
            self.emit(ChatEvent::PermissionMode(mode));
        }
        for inbound in inbox {
            match inbound {
                Inbound::Order(order) => self.handle(order),
                Inbound::Line { run, line } => self.line(run, &line),
                Inbound::Exited { run } => self.exited(run),
                Inbound::Models(catalog) => {
                    self.models = Some(catalog.models.clone());
                    (self.sink)(LiveEvent::Ready(catalog));
                    for prompt in std::mem::take(&mut self.waiting) {
                        self.send_or_report(&prompt);
                    }
                }
                Inbound::Stop => break,
            }
        }
        if let Some(running) = self.running.take() {
            running.kill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prompt_is_one_user_line_on_stdin() -> serde_json::Result<()> {
        assert_eq!(
            user_line("fix \"it\"\nnow")?,
            r#"{"event":"user","message":{"content":"fix \"it\"\nnow"}}"#
        );
        Ok(())
    }
}
