use super::*;
use crate::{runtime::bridge::Bridge, runtime::profile::Profile, State};
use krad_client::InProcess;
use krad_domain::{
    new_session_id, AcpWanted, AgentPreset, EnvironmentData, EnvironmentEdit, GroupId, LiveSession,
    NodeEdit, NodePlace, SessionEdit, SessionId, TerminalNode,
};
use krad_protocol::{ChatCommand, ChatOpen, Command, Reply};
use rune::{Env, Runtime};
use std::time::{Duration, Instant};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const WORKSPACE: &str = "workspace";
const DEADLINE: Duration = Duration::from_secs(10);
const PAUSE: Duration = Duration::from_millis(5);
const DESKTOP: SessionId = SessionId(1);
const PHONE: SessionId = SessionId(2);

struct Desk {
    rt: Runtime<State>,
    phone: InProcess,
    group: GroupId,
}

impl Desk {
    fn open() -> Result<Self, Box<dyn std::error::Error>> {
        let mut data = EnvironmentData::empty(EnvironmentName::new(WORKSPACE.into()));
        let group = data.add_group(std::env::temp_dir(), None);
        let mut setup = krad_runtime::RuntimeSetup::default();
        setup.environments.state.environments.push(data.clone());
        let phone = InProcess::new(krad_runtime::Runtime::start(setup)?);
        let mut state = State::default();
        state.home.bridge = Bridge::for_client(phone.clone())?;
        state.home.profile = Load::Ready(Profile {
            environments: vec![data.into()],
            ..Profile::default()
        });
        let env = Env {
            system_dark: true,
            scale: 1.,
        };
        let rt = Runtime::new(state, crate::view, (1440., 900.), env);
        let mut desk = Self { rt, phone, group };
        desk.until("connected", |home| home.bridge.connected());
        Ok(desk)
    }

    fn until(&mut self, what: &str, is_met: impl Fn(&Model) -> bool) {
        let started = Instant::now();
        while !is_met(&self.rt.state.home) {
            assert!(started.elapsed() < DEADLINE, "never {what}");
            self.rt.update(|s, tx| {
                s.home.poll(tx);
            });
            std::thread::sleep(PAUSE);
        }
    }

    fn send(&self, command: impl Into<Command>) -> TestResult {
        let handle = self.phone.handle();
        match handle
            .send(handle.next_request(), command.into())
            .wait_timeout(DEADLINE)?
        {
            Reply::Accepted => Ok(()),
            Reply::Refused { message, .. } => Err(message.into()),
        }
    }

    fn edit(&self, edit: impl Into<EnvironmentEdit>) -> TestResult {
        self.send((EnvironmentName::new(WORKSPACE.into()), edit.into()))
    }

    fn start_chat(&self, session: SessionId, terminal: TerminalId) -> TestResult {
        self.edit(SessionEdit::Open {
            session,
            group: Some(self.group),
            name: String::new(),
            shown: true,
        })?;
        let mut node: TerminalNode = serde_json::from_str(
            r#"{"id":1,"title":"New chat","kind":"Chat","state":"Idle","harness":"Gateway"}"#,
        )?;
        node.id = terminal;
        node.group = Some(self.group);
        self.edit(NodeEdit::Open {
            node: Box::new(node),
            place: NodePlace::Tab { anchor: None },
        })?;
        self.send(Command::Chat(ChatCommand::Open {
            chat: chat(terminal),
            start: Box::new(ChatOpen {
                harness: AgentPreset::Gateway,
                model: None,
                effort: None,
                permission_mode: None,
                mcp_servers: None,
                acp: AcpWanted::default(),
                session: LiveSession::Start(new_session_id()),
                messages: Vec::new(),
                notices: Vec::new(),
            }),
        }))
    }
}

fn chat(terminal: TerminalId) -> AgentRef {
    AgentRef {
        environment: EnvironmentName::new(WORKSPACE.into()),
        terminal,
    }
}

fn sessions(home: &Model) -> Vec<(Option<SessionId>, String)> {
    home.group().map_or_else(Vec::new, |group| {
        group
            .sessions
            .iter()
            .map(|session| (session.id, session.title.clone()))
            .collect()
    })
}

fn is_listed(home: &Model, id: SessionId) -> bool {
    sessions(home)
        .iter()
        .any(|(session, _)| *session == Some(id))
}

#[test]
fn a_session_from_another_client_appears_is_renamed_and_goes_away() -> TestResult {
    let mut desk = Desk::open()?;
    desk.start_chat(DESKTOP, TerminalId(1))?;
    desk.until("listed", |home| is_listed(home, DESKTOP));
    desk.rt.update(|s, _| s.home.open_in_group(0, 0));

    desk.start_chat(PHONE, TerminalId(2))?;
    desk.until("listed", |home| is_listed(home, PHONE));
    desk.edit(SessionEdit::Rename {
        session: PHONE,
        name: "From the phone".into(),
    })?;
    desk.until("renamed", |home| {
        sessions(home).contains(&(Some(PHONE), "From the phone".into()))
    });
    assert_eq!(sessions(&desk.rt.state.home).len(), 2);
    assert_eq!(desk.rt.state.home.selected(), Some(0));

    desk.edit(NodeEdit::Close {
        terminal: TerminalId(1),
    })?;
    desk.edit(SessionEdit::Close { session: DESKTOP })?;
    desk.until("closed", |home| !is_listed(home, DESKTOP));
    assert!(is_listed(&desk.rt.state.home, PHONE));
    Ok(())
}

#[test]
fn a_chat_from_another_client_stays_live_after_reloading_the_profile() -> TestResult {
    let mut desk = Desk::open()?;
    desk.start_chat(PHONE, TerminalId(1))?;
    let saved = desk
        .phone
        .handle()
        .snapshot(krad_protocol::Scope::Runtime)
        .wait_timeout(DEADLINE)?;
    desk.rt.update(|s, _| {
        s.home.profile = Load::Ready(Profile {
            environments: saved.environments.into_iter().map(Into::into).collect(),
            ..Profile::default()
        });
        s.home.open_in_group(0, 0);
    });
    desk.until("live", |home| {
        home.chat_key() == Some(chat(TerminalId(1))) && home.bridge.context_chat().is_some()
    });
    assert_eq!(sessions(&desk.rt.state.home).len(), 1);
    Ok(())
}
