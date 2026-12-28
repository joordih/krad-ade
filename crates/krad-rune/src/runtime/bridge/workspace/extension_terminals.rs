use super::super::{Bridge, Request};
use super::extensions::Job;
use crate::runtime::extensions::{Listener, TerminalRequest};
use crate::runtime::mutations;
use crate::ui::Load;
use futures::channel::oneshot;
use futures::executor::block_on;
use futures::future::{select, Either};
use krad_client::{InProcess, RuntimeClient};
use krad_domain::{
    parse_wsl_path, AgentPreset, EnvironmentName, Host, LaunchIntent, PromptOutcome, PromptReply,
    PromptSpec, SessionId, TerminalId,
};
use krad_protocol::{AgentRef, Answer, Command, PromptCommand, Reply, TerminalCommand, WriteBy};
use krad_runtime::{HostShell, Pending, TerminalLaunch};
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;

const OFFLINE: &str = "Runtime unavailable";
const QUESTION_THREAD: &str = "rune-extension-question";
const WAIT: Duration = Duration::from_secs(10);

pub(in crate::runtime::bridge) struct Opening {
    host: Host,
    session: Option<SessionId>,
    request: TerminalRequest,
    reply: Sender<Result<TerminalId, String>>,
}

impl Opening {
    pub(super) fn run(self, client: &InProcess) {
        if self.reply.send(self.open(client)).is_err() {
            tracing::debug!("nobody waits for the extension's terminal");
        }
    }

    fn open(&self, client: &InProcess) -> Result<TerminalId, String> {
        let request = &self.request;
        let destination = mutations::Destination {
            environment: request.environment.as_str(),
            host: &self.host,
        };
        let id = mutations::add_titled(
            client,
            destination,
            &request.root,
            self.session,
            &request.title,
        )?;
        let terminal = AgentRef {
            environment: request.environment.clone(),
            terminal: id,
        };
        let cwd = Some(request.cwd.clone());
        let handle = client.handle();
        let Some(command) = &request.command else {
            let intent = LaunchIntent::Preset {
                preset: AgentPreset::Shell,
            };
            let open = TerminalCommand::Open {
                terminal,
                intent,
                cwd,
            };
            let reply = handle.send(handle.next_request(), Command::Terminal(open));
            return match reply.wait_timeout(WAIT).map_err(|e| e.to_string())? {
                Reply::Accepted => Ok(id),
                Reply::Refused { message, .. } => Err(message),
            };
        };
        let in_wsl = self.host.is_local() && parse_wsl_path(&request.cwd).is_some();
        let launch = TerminalLaunch {
            program: command.program.clone(),
            args: command.args.clone(),
            cwd,
            vars: command.env.clone().into_iter().collect(),
            place: handle.host_place(&self.host, HostShell::Given, in_wsl),
            harness: None,
            prefill: Vec::new(),
            typed: None,
            tap: None,
        };
        drop(handle.open_terminal(terminal, launch));
        Ok(id)
    }
}

pub(in crate::runtime::bridge) struct Asking {
    spec: Box<PromptSpec>,
    listener: Listener,
}

fn reply_of(answer: Answer) -> Option<PromptReply> {
    match answer {
        Answer::Prompted { settled } => match settled.outcome {
            PromptOutcome::Answered { reply } => Some(reply),
            PromptOutcome::Ended { .. } => None,
        },
        _ => None,
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Ending {
    Told(Option<PromptReply>),
    Left,
}

fn wait(answer: Pending<Answer>, left: oneshot::Receiver<()>) -> Ending {
    match block_on(select(answer, left)) {
        Either::Left((answer, _)) => Ending::Told(answer.ok().and_then(reply_of)),
        Either::Right(_) => Ending::Left,
    }
}

impl Asking {
    pub(super) fn start(self, client: &InProcess) {
        let command = Command::Prompt(PromptCommand::Raise { spec: self.spec });
        let (reply, answer) = client.handle().send_asking(client.next_request(), command);
        let (listener, left) = self.listener.split();
        let started = std::thread::Builder::new()
            .name(QUESTION_THREAD.to_owned())
            .spawn(move || {
                drop(reply);
                if let Ending::Told(reply) = wait(answer, left) {
                    listener.tell(reply);
                }
            });
        if let Err(error) = started {
            tracing::warn!(%error, "an extension's question could not be asked");
        }
    }
}

impl Bridge {
    pub(crate) fn open_extension_terminal(
        &self,
        request: TerminalRequest,
        session: Option<SessionId>,
    ) -> Load<TerminalId> {
        let (reply, receiver) = channel();
        let job = Opening {
            host: self.workspace_host(request.environment.as_str()).clone(),
            session,
            request,
            reply,
        };
        if self.send_extension_job(Job::Terminal(Box::new(job))) {
            Load::Pending(receiver)
        } else {
            Load::Failed(OFFLINE.into())
        }
    }

    pub(crate) fn ask_for_extension(&self, spec: Box<PromptSpec>, listener: Listener) {
        if !self.connected() || self.read_only() {
            return listener.split().0.tell(None);
        }
        if !self.send_extension_job(Job::Ask(Asking { spec, listener })) {
            tracing::debug!("an extension's question was not asked");
        }
    }

    pub(crate) fn write_extension_terminal(
        &self,
        environment: EnvironmentName,
        terminal: TerminalId,
        text: String,
    ) {
        let command = TerminalCommand::Write {
            terminal: AgentRef {
                environment,
                terminal,
            },
            bytes: text.into_bytes(),
            by: WriteBy::App,
        };
        if !self.send_extension_job(Job::Write(command)) {
            tracing::debug!("an extension's text was not typed");
        }
    }

    pub(super) fn send_extension_job(&self, job: Job) -> bool {
        let link = self.link.as_ref();
        self.connected()
            && !self.read_only()
            && link.is_some_and(|link| link.send.send(Request::Extension(job)).is_ok())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use krad_domain::{EnvironmentData, PromptAsker, PromptForm, PromptItem, WhenNobody};
    use krad_extensions::api::protocol::TerminalCommand as Launch;
    use krad_protocol::{PromptId, Scope, Snapshot};
    use krad_runtime::{Runtime, RuntimeSetup};
    use std::time::Instant;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    const PAUSE: Duration = Duration::from_millis(10);

    fn client() -> std::io::Result<InProcess> {
        let mut data = EnvironmentData::empty(EnvironmentName::new("main".to_owned()));
        data.add_group(std::env::temp_dir(), None);
        let mut setup = RuntimeSetup::default();
        setup.environments.state.environments.push(data);
        Ok(InProcess::new(Runtime::start(setup)?))
    }

    fn until<T>(
        client: &InProcess,
        found: impl Fn(&Snapshot) -> Option<T>,
    ) -> Result<T, Box<dyn std::error::Error>> {
        let deadline = Instant::now() + WAIT;
        loop {
            let snapshot = client.handle().snapshot(Scope::Runtime);
            if let Some(found) = found(&snapshot.wait_timeout(WAIT)?) {
                return Ok(found);
            }
            if Instant::now() > deadline {
                return Err("the runtime never got there".into());
            }
            std::thread::sleep(PAUSE);
        }
    }

    fn opening(args: &[&str]) -> Opening {
        let (reply, _) = channel();
        let folder = std::env::temp_dir();
        Opening {
            host: Host::Local,
            session: None,
            request: TerminalRequest {
                environment: EnvironmentName::new("main".to_owned()),
                root: folder.clone(),
                cwd: folder,
                title: "shell of web".to_owned(),
                command: Some(Launch {
                    program: "/bin/sh".to_owned(),
                    args: args.iter().map(|arg| (*arg).to_owned()).collect(),
                    env: std::collections::BTreeMap::new(),
                }),
            },
            reply,
        }
    }

    #[test]
    fn a_command_runs_in_a_titled_terminal_next_to_the_ones_already_open() -> TestResult {
        let client = client()?;
        let first = opening(&["-c", "sleep 30"]).open(&client)?;
        let second = opening(&["-c", "sleep 30"]).open(&client)?;
        assert_ne!(first, second);
        let (titles, sessions) = until(&client, |snapshot| {
            let running = snapshot.terminals.iter().filter(|t| t.run.is_running());
            let data = snapshot.environments.first()?;
            let titles: Vec<String> = data.nodes.iter().map(|node| node.title.clone()).collect();
            (running.count() == 2).then_some((titles, data.sessions.len()))
        })?;
        assert_eq!(titles, ["shell of web", "shell of web"]);
        assert_eq!(sessions, 1);
        Ok(())
    }

    fn raised(
        client: &InProcess,
    ) -> Result<(PromptId, Pending<Answer>), Box<dyn std::error::Error>> {
        let spec = PromptSpec {
            title: "Remove it?".to_owned(),
            detail: None,
            form: PromptForm::Choice {
                items: vec![PromptItem::new("confirm", "Remove")],
                allow_other: false,
            },
            timeout_secs: WAIT.as_secs(),
            when_nobody: WhenNobody::Wait,
            asker: PromptAsker::Extension {
                extension: "Docker".to_owned(),
            },
        };
        let raise = PromptCommand::Raise {
            spec: Box::new(spec),
        };
        let (_, answer) = client
            .handle()
            .send_asking(client.next_request(), Command::Prompt(raise));
        let id = until(client, |snapshot| {
            snapshot.hosts.asked.first().map(|asked| asked.prompt)
        })?;
        Ok((id, answer))
    }

    #[test]
    fn a_question_brings_back_what_the_user_chose() -> TestResult {
        let client = client()?;
        let (prompt, answer) = raised(&client)?;
        let reply = PromptReply::Chosen {
            id: "confirm".to_owned(),
        };
        client.post(Command::Prompt(PromptCommand::Answer {
            prompt,
            reply: reply.clone(),
        }));
        let (_leave, left) = oneshot::channel();
        assert_eq!(wait(answer, left), Ending::Told(Some(reply)));
        Ok(())
    }

    #[test]
    fn a_question_leaves_the_screen_when_its_asker_does() -> TestResult {
        let client = client()?;
        let (_, answer) = raised(&client)?;
        let (leave, left) = oneshot::channel();
        drop(leave);
        assert_eq!(wait(answer, left), Ending::Left);
        client.handle().tick();
        until(&client, |snapshot| {
            snapshot.hosts.asked.is_empty().then_some(())
        })
    }
}
