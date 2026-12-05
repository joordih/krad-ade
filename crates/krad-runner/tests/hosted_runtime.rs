#![cfg(unix)]

use futures::executor::block_on;
use futures::StreamExt as _;
use krad_agents::{call, Caller, Request, Response, TerminalHandle};
use krad_client::{ClientError, Cursor, Feeds, Runner, RuntimeClient};
use krad_domain::{
    EnvironmentData, EnvironmentName, InstallId, Pairing, PairingPermission, PairingPermissions,
    RuntimeState, TerminalId, ToolDecision,
};
use krad_protocol::{
    AgentRef, Answer, BusCommand, Command, ErrorCode, EventKind, Feed, Hello, PairingAnswer,
    PairingCommand, PendingAsk, ProtocolVersion, Reply, RuntimeCommand, TerminalCommand, WriteBy,
};
use krad_runner::{bind_runtime_socket, pair_over_ssh, RuntimeServer};
use krad_runtime::{
    BusSetup, EnvironmentsSetup, Runtime, RuntimeHandle, RuntimeSetup, TerminalLaunch,
    TerminalPlace,
};
use std::error::Error;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::thread::{self, JoinHandle};

type TestResult = Result<(), Box<dyn Error>>;

const BUILD: &str = "0.0.0-test";
const ENVIRONMENT: &str = "runner";
const CALLER: u64 = 1;
const ASKED_TOOL: &str = "Bash";
const FIRST_INSTALL: &str = "0123456789abcdef";
const SECOND_INSTALL: &str = "fedcba9876543210";
const PHONE_INSTALL: &str = "aaaabbbbccccdddd";
const NO_BUS: &str = "the runner's runtime serves no bus";
const FEED_ENDED: &str = "the feed ended";

struct Hosted {
    root: PathBuf,
    runtime: RuntimeHandle,
}

impl Drop for Hosted {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).ok();
    }
}

fn hosted(name: &str) -> Result<Hosted, Box<dyn Error>> {
    let root = std::env::temp_dir().join(format!("krad-hosted-{name}-{}", std::process::id()));
    let runtime = Runtime::start(RuntimeSetup {
        bus: Some(BusSetup::default()),
        ..RuntimeSetup::default()
    })?;
    let listener = bind_runtime_socket(&root)?;
    let server = RuntimeServer::new(runtime.clone(), &root);
    thread::spawn(move || server.serve(&listener));
    Ok(Hosted { root, runtime })
}

impl Hosted {
    fn pair(&self, install: &str) -> Result<Pairing, Box<dyn Error>> {
        let install: InstallId = install.parse()?;
        let token = pair_over_ssh(&self.root, &install, "laptop".parse()?)?;
        Ok(Pairing { install, token })
    }

    fn connect(&self, hello: Hello) -> Result<Runner, ClientError> {
        let socket = krad_host::runner::runtime_socket(&self.root);
        let stream = UnixStream::connect(socket).map_err(|_| ClientError::Stopped)?;
        let reading = stream.try_clone().map_err(|_| ClientError::Stopped)?;
        Runner::connect(reading, stream, hello)
    }

    fn paired(&self, pairing: Pairing) -> Result<Runner, ClientError> {
        self.connect(Hello::paired(BUILD, pairing))
    }

    fn ask_in_background(&self) -> Result<JoinHandle<Option<Response>>, Box<dyn Error>> {
        let endpoint = &self.runtime.bus().ok_or(NO_BUS)?.endpoint;
        let address = endpoint.address.to_string();
        let token = endpoint.token.clone();
        let caller = Caller::Terminal(TerminalHandle {
            environment: ENVIRONMENT.to_owned(),
            terminal: CALLER,
        });
        let request = Request::Ask {
            tool: ASKED_TOOL.to_owned(),
            input: serde_json::json!({ "command": "rm -rf build" }),
            suggestions: Vec::new(),
            call: None,
        };
        Ok(thread::spawn(move || {
            call(&address, &token, &caller, request).ok()
        }))
    }
}

fn following(client: &Runner) -> Result<Feeds, Box<dyn Error>> {
    let mut feeds = client.subscribe(None);
    match block_on(feeds.next()).ok_or(FEED_ENDED)? {
        Feed::Snapshot(_) => Ok(feeds),
        Feed::Event(_) => Err("the feed did not start with a snapshot".into()),
    }
}

fn next_ask(feeds: &mut Feeds) -> Result<PendingAsk, Box<dyn Error>> {
    loop {
        if let Feed::Event(event) = block_on(feeds.next()).ok_or(FEED_ENDED)? {
            if let EventKind::AskPending(pending) = event.kind {
                return Ok(pending);
            }
        }
    }
}

fn answer(
    client: &Runner,
    pending: &PendingAsk,
    decision: ToolDecision,
) -> Result<Reply, ClientError> {
    block_on(client.send(Command::Bus(BusCommand::AnswerAsk {
        ask: pending.ask,
        decision,
    })))
}

fn allow() -> ToolDecision {
    ToolDecision::Allow {
        updated_input: None,
        permissions: Vec::new(),
    }
}

#[test]
fn two_clients_of_one_runner_see_the_same_ask_and_only_one_answers_it() -> TestResult {
    let hosted = hosted("two")?;
    let first = hosted.paired(hosted.pair(FIRST_INSTALL)?)?;
    let second = hosted.paired(hosted.pair(SECOND_INSTALL)?)?;
    assert_eq!(first.welcome().permissions, Some(PairingPermissions::all()));
    assert_ne!(first.next_request(), second.next_request());
    let mut first_feed = following(&first)?;
    let mut second_feed = following(&second)?;
    let asked = hosted.ask_in_background()?;
    let seen_first = next_ask(&mut first_feed)?;
    let seen_second = next_ask(&mut second_feed)?;
    assert_eq!(seen_first, seen_second);
    assert_eq!(answer(&first, &seen_first, allow())?, Reply::Accepted);
    let late = ToolDecision::Deny {
        message: "late".to_owned(),
        interrupt: false,
    };
    assert!(matches!(
        answer(&second, &seen_second, late)?,
        Reply::Refused {
            code: ErrorCode::AlreadyAnswered,
            ..
        }
    ));
    assert_eq!(
        asked.join().map_err(|_| "the caller panicked")?,
        Some(Response::Decided(allow()))
    );
    Ok(())
}

#[test]
fn a_second_client_pairs_with_a_code_instead_of_ssh_and_can_be_revoked() -> TestResult {
    let hosted = hosted("code")?;
    let admin = hosted.paired(hosted.pair(FIRST_INSTALL)?)?;
    let read: PairingPermissions = [PairingPermission::Read].into_iter().collect();
    let PairingAnswer::Code { code, .. } =
        block_on(admin.pairing(PairingCommand::CreatePairingCode {
            permissions: read.clone(),
        }))?
    else {
        return Err("no pairing code".into());
    };
    let newcomer = hosted.connect(Hello::new(BUILD))?;
    assert_eq!(
        newcomer.welcome().permissions,
        Some(PairingPermissions::default())
    );
    assert!(matches!(
        block_on(newcomer.pairing(PairingCommand::ListPairings)),
        Err(ClientError::Refused {
            code: ErrorCode::Forbidden,
            ..
        })
    ));
    let install: InstallId = PHONE_INSTALL.parse()?;
    let redeem = PairingCommand::RedeemPairingCode {
        code,
        install: install.clone(),
        device: "phone".parse()?,
    };
    let PairingAnswer::Redeemed { token, permissions } =
        block_on(newcomer.pairing(redeem.clone()))?
    else {
        return Err("the code was not redeemed".into());
    };
    assert_eq!(permissions, read);
    assert!(
        block_on(newcomer.pairing(redeem)).is_err(),
        "a code is used once"
    );
    let phone_pairing = Pairing {
        install: install.clone(),
        token,
    };
    let phone = hosted.paired(phone_pairing.clone())?;
    assert_eq!(phone.welcome().permissions, Some(read));
    let mut phone_feed = following(&phone)?;
    let asked = hosted.ask_in_background()?;
    let pending = next_ask(&mut phone_feed)?;
    assert!(matches!(
        answer(&phone, &pending, allow())?,
        Reply::Refused {
            code: ErrorCode::Forbidden,
            ..
        }
    ));
    assert_eq!(answer(&admin, &pending, allow())?, Reply::Accepted);
    drop(asked.join());
    let PairingAnswer::Pairings { devices } =
        block_on(admin.pairing(PairingCommand::ListPairings))?
    else {
        return Err("no pairings listed".into());
    };
    let phone_device = devices
        .iter()
        .find(|device| device.install == install)
        .ok_or("the phone is not listed")?;
    assert_eq!(phone_device.device.as_str(), "phone");
    assert_eq!(
        block_on(admin.pairing(PairingCommand::RevokePairing {
            install: install.clone()
        }))?,
        PairingAnswer::Revoked
    );
    while block_on(phone_feed.next()).is_some() {}
    assert!(matches!(
        hosted.paired(phone_pairing),
        Err(ClientError::Refused {
            code: ErrorCode::Forbidden,
            ..
        })
    ));
    Ok(())
}

#[test]
fn a_client_of_another_major_version_is_refused_as_unsupported() -> TestResult {
    let hosted = hosted("version")?;
    let mut hello = Hello::paired(BUILD, hosted.pair(FIRST_INSTALL)?);
    hello.protocol = ProtocolVersion(ProtocolVersion::CURRENT.0 + 1);
    assert!(matches!(
        hosted.connect(hello),
        Err(ClientError::Refused {
            code: ErrorCode::Unsupported,
            ..
        })
    ));
    let client = hosted.paired(hosted.pair(FIRST_INSTALL)?)?;
    assert!(matches!(
        block_on(client.send(Command::Unknown))?,
        Reply::Refused {
            code: ErrorCode::Unsupported,
            ..
        }
    ));
    Ok(())
}

#[test]
fn a_desktop_back_on_the_same_runner_run_resumes_from_its_seq() -> TestResult {
    let hosted = hosted("resume")?;
    let pairing = hosted.pair(FIRST_INSTALL)?;
    let away = hosted.paired(pairing.clone())?;
    let mut cursor = Cursor::default();
    assert_eq!(cursor.welcomed(away.welcome()), None);
    let mut feed = away.subscribe(None);
    let snapshot = block_on(feed.next()).ok_or(FEED_ENDED)?;
    assert!(matches!(snapshot, Feed::Snapshot(_)));
    cursor.heard(&snapshot);
    drop(feed);
    drop(away);
    let asked = hosted.ask_in_background()?;
    let back = hosted.paired(pairing)?;
    let since = cursor.welcomed(back.welcome());
    assert!(since.is_some(), "the runner's runtime kept its run");
    let mut resumed = back.subscribe(since);
    let first = block_on(resumed.next()).ok_or(FEED_ENDED)?;
    let Feed::Event(first) = first else {
        return Err("a client back within the ring got a snapshot".into());
    };
    let pending = match first.kind {
        EventKind::AskPending(pending) => pending,
        _ => next_ask(&mut resumed)?,
    };
    assert_eq!(answer(&back, &pending, allow())?, Reply::Accepted);
    assert_eq!(
        asked.join().map_err(|_| "the caller panicked")?,
        Some(Response::Decided(allow()))
    );
    Ok(())
}

#[test]
fn a_remote_client_answers_the_bus_requests_the_runtime_delegates() -> TestResult {
    let hosted = hosted("delegations")?;
    let client = hosted.paired(hosted.pair(FIRST_INSTALL)?)?;
    let mut delegated = client.take_delegations();
    let endpoint = &hosted.runtime.bus().ok_or(NO_BUS)?.endpoint;
    let (address, token) = (endpoint.address.to_string(), endpoint.token.clone());
    let opened = std::path::PathBuf::from("/runner/repos/api/README.md");
    let wanted = opened.clone();
    let asking = thread::spawn(move || {
        let request = Request::OpenFile {
            path: wanted,
            position: None,
        };
        call(&address, &token, &Caller::Client, request).ok()
    });
    let request = block_on(delegated.next()).ok_or("nothing was delegated")?;
    assert_eq!(request.from, Caller::Client);
    assert!(matches!(&request.request, Request::OpenFile { path, .. } if *path == opened));
    let answered = block_on(client.send(Command::Bus(BusCommand::Respond {
        delegation: request.delegation,
        response: Response::Noted,
    })))?;
    assert_eq!(answered, Reply::Accepted);
    assert_eq!(
        asking.join().map_err(|_| "the caller panicked")?,
        Some(Response::Noted)
    );
    let again = block_on(client.send(Command::Bus(BusCommand::Respond {
        delegation: request.delegation,
        response: Response::Noted,
    })))?;
    assert!(matches!(
        again,
        Reply::Refused {
            code: ErrorCode::NotFound,
            ..
        }
    ));
    Ok(())
}

#[test]
fn a_query_answer_goes_only_to_the_asking_connection_and_never_broadcasts() -> TestResult {
    let hosted = hosted("private-answers")?;
    let admin = hosted.paired(hosted.pair(FIRST_INSTALL)?)?;
    let read: PairingPermissions = [PairingPermission::Read].into_iter().collect();
    let PairingAnswer::Code { code, .. } =
        block_on(admin.pairing(PairingCommand::CreatePairingCode { permissions: read }))?
    else {
        return Err("no pairing code".into());
    };
    let newcomer = hosted.connect(Hello::new(BUILD))?;
    let install: InstallId = PHONE_INSTALL.parse()?;
    let PairingAnswer::Redeemed { token, .. } =
        block_on(newcomer.pairing(PairingCommand::RedeemPairingCode {
            code,
            install: install.clone(),
            device: "reader".parse()?,
        }))?
    else {
        return Err("code not redeemed".into());
    };
    let bystander = hosted.paired(Pairing { install, token })?;
    let mut bystander_feed = following(&bystander)?;

    let answer = block_on(admin.ask(Command::Runtime(RuntimeCommand::Describe)))?;
    assert!(matches!(answer, Answer::Catalog(_)));

    let ping_id = admin.next_request();
    assert_eq!(
        block_on(admin.send_as(ping_id, Command::Runtime(RuntimeCommand::Ping)))?,
        Reply::Accepted
    );
    loop {
        let Feed::Event(event) = block_on(bystander_feed.next()).ok_or(FEED_ENDED)? else {
            return Err("unexpected snapshot".into());
        };
        if event.kind == (EventKind::Pong { request: ping_id }) {
            return Ok(());
        }
    }
}

fn collect_until_marker(
    stream: &mut krad_client::TerminalBytesFeed,
    marker: &str,
) -> Result<String, Box<dyn Error>> {
    let mut collected = String::new();
    while !collected.contains(marker) {
        let chunk = block_on(stream.next()).ok_or("terminal stream ended early")?;
        collected.push_str(&String::from_utf8_lossy(&chunk));
    }
    Ok(collected)
}

#[test]
fn identical_terminal_ids_in_different_environments_stay_isolated_and_unwatching_stops_forwarding(
) -> TestResult {
    let root = std::env::temp_dir().join(format!("krad-hosted-terms-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&root));
    std::fs::create_dir_all(&root)?;
    let env_a = EnvironmentName::new("A".to_owned());
    let env_b = EnvironmentName::new("B".to_owned());
    let runtime = Runtime::start(RuntimeSetup {
        environments: EnvironmentsSetup {
            state: RuntimeState {
                environments: vec![
                    EnvironmentData::empty(env_a.clone()),
                    EnvironmentData::empty(env_b.clone()),
                ],
                ..RuntimeState::default()
            },
            file: None,
        },
        ..RuntimeSetup::default()
    })?;
    let listener = bind_runtime_socket(&root)?;
    let server = RuntimeServer::new(runtime.clone(), &root);
    thread::spawn(move || server.serve(&listener));

    let ref_a = AgentRef {
        environment: env_a,
        terminal: TerminalId(1),
    };
    let ref_b = AgentRef {
        environment: env_b,
        terminal: TerminalId(1),
    };
    let launch = || TerminalLaunch {
        program: "/bin/sh".to_owned(),
        args: Vec::new(),
        cwd: None,
        vars: Vec::new(),
        place: TerminalPlace::Here,
        harness: None,
        prefill: Vec::new(),
        typed: None,
        tap: None,
    };
    let _view_a = runtime.open_terminal(ref_a.clone(), launch());
    let _view_b = runtime.open_terminal(ref_b.clone(), launch());

    let install: InstallId = FIRST_INSTALL.parse()?;
    let token = pair_over_ssh(&root, &install, "laptop".parse()?)?;
    let socket = krad_host::runner::runtime_socket(&root);
    let stream = UnixStream::connect(socket)?;
    let reading = stream.try_clone()?;
    let client = Runner::connect(
        reading,
        stream,
        Hello::paired(BUILD, Pairing { install, token }),
    )?;

    let (reply_a, mut watch_a) = client.watch_terminal(ref_a.clone());
    assert_eq!(block_on(reply_a)?, Reply::Accepted);
    let (reply_b, mut watch_b) = client.watch_terminal(ref_b.clone());
    assert_eq!(block_on(reply_b)?, Reply::Accepted);

    assert_eq!(
        block_on(client.send(Command::Terminal(TerminalCommand::Write {
            terminal: ref_a.clone(),
            bytes: b"printf 'ONLY_IN_A_1\\n'\n".to_vec(),
            by: WriteBy::User,
        })))?,
        Reply::Accepted
    );
    assert_eq!(
        block_on(client.send(Command::Terminal(TerminalCommand::Write {
            terminal: ref_b.clone(),
            bytes: b"printf 'ONLY_IN_B_1\\n'\n".to_vec(),
            by: WriteBy::User,
        })))?,
        Reply::Accepted
    );

    let out_a = collect_until_marker(&mut watch_a, "ONLY_IN_A_1")?;
    let out_b = collect_until_marker(&mut watch_b, "ONLY_IN_B_1")?;
    assert!(!out_a.contains("ONLY_IN_B_1"));
    assert!(!out_b.contains("ONLY_IN_A_1"));

    drop(watch_a);
    let (rewatch_reply, mut watch_b2) = client.watch_terminal(ref_b.clone());
    assert_eq!(block_on(rewatch_reply)?, Reply::Accepted);
    let leftover: Vec<_> = block_on(watch_b.by_ref().collect());
    assert!(leftover
        .iter()
        .all(|chunk| !String::from_utf8_lossy(chunk).contains("UNIQUE_MARKER_ONCE")));
    drop(watch_b);
    assert_eq!(
        block_on(client.send(Command::Terminal(TerminalCommand::Write {
            terminal: ref_b,
            bytes: b"printf '%s%s\\n' UNIQUE _MARKER_ONCE\n".to_vec(),
            by: WriteBy::User,
        })))?,
        Reply::Accepted
    );
    let out_b2 = collect_until_marker(&mut watch_b2, "UNIQUE_MARKER_ONCE")?;
    assert_eq!(out_b2.matches("UNIQUE_MARKER_ONCE").count(), 1);
    drop(std::fs::remove_dir_all(&root));
    Ok(())
}
