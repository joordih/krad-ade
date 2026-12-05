use futures::executor::block_on;
use futures::StreamExt as _;
use krad_protocol::{
    AttentionSnapshot, BusSnapshot, Command, ErrorCode, Event, EventKind, Feed, HealthSnapshot,
    ModelsSnapshot, Reply, RequestId, RuntimeCommand, Scope, Seq, Snapshot, UsageSnapshot,
};
use krad_runtime::{EventReceiver, Runtime, RuntimeHandle, RuntimeSetup};
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

const FLOOD: u64 = 4096;
const FEED_ENDED: &str = "the feed ended";
const NOT_A_SNAPSHOT: &str = "the feed did not start from a snapshot";

fn ping(runtime: &RuntimeHandle, id: u64) -> Result<Reply, Box<dyn Error>> {
    Ok(block_on(runtime.send(
        RequestId(id),
        Command::Runtime(RuntimeCommand::Ping),
    ))?)
}

fn next(events: &mut EventReceiver) -> Result<Feed, Box<dyn Error>> {
    Ok(block_on(events.next()).ok_or(FEED_ENDED)?)
}

fn start_seq(events: &mut EventReceiver) -> Result<Seq, Box<dyn Error>> {
    match next(events)? {
        Feed::Snapshot(snapshot) => Ok(snapshot.seq),
        Feed::Event(_) => Err(NOT_A_SNAPSHOT.into()),
    }
}

fn pong(seq: u64, request: u64) -> Feed {
    Feed::Event(Event {
        seq: Seq(seq),
        kind: EventKind::Pong {
            request: RequestId(request),
        },
    })
}

#[test]
fn a_known_command_is_accepted_and_an_unknown_one_refused_as_unsupported() -> TestResult {
    let runtime = Runtime::start(RuntimeSetup::default())?;
    assert_eq!(ping(&runtime, 1)?, Reply::Accepted);
    for command in [Command::Unknown, Command::Runtime(RuntimeCommand::Unknown)] {
        let reply = block_on(runtime.send(RequestId(2), command))?;
        assert!(matches!(
            reply,
            Reply::Refused {
                code: ErrorCode::Unsupported,
                ..
            }
        ));
    }
    Ok(())
}

#[test]
fn a_subscriber_starts_from_a_snapshot_and_receives_events_with_rising_seqs() -> TestResult {
    let runtime = Runtime::start(RuntimeSetup::default())?;
    ping(&runtime, 1)?;
    let mut events = runtime.subscribe();
    assert_eq!(start_seq(&mut events)?, Seq(1));
    for id in 10..13 {
        ping(&runtime, id)?;
    }
    let received = (0..3)
        .map(|_| next(&mut events))
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(received, vec![pong(2, 10), pong(3, 11), pong(4, 12)]);
    let mut snapshot = block_on(runtime.snapshot(Scope::Runtime))?;
    assert!(snapshot.kraddies.opened_at.is_some());
    assert_eq!(snapshot.kraddies.kraddies.len(), 0);
    *snapshot.kraddies = krad_protocol::KraddiesSnapshot::default();
    assert_eq!(
        snapshot,
        Snapshot {
            scope: Scope::Runtime,
            seq: Seq(4),
            bus: BusSnapshot::default(),
            attention: AttentionSnapshot::default(),
            health: HealthSnapshot::default(),
            usage: UsageSnapshot::default(),
            models: ModelsSnapshot::default(),
            environments: Vec::new(),
            terminals: Vec::new(),
            hosts: Box::default(),
            chats: Vec::new(),
            opencode: krad_protocol::OpencodeSnapshot::default(),
            gateway: krad_protocol::GatewayState::default(),
            settings: Box::default(),
            git: Vec::new(),
            kraddies: Box::default(),
            runners: Box::default(),
            hosted: Vec::new(),
            problems: Vec::new(),
        }
    );
    Ok(())
}

#[test]
fn every_subscriber_receives_the_same_events() -> TestResult {
    let runtime = Runtime::start(RuntimeSetup::default())?;
    let mut first = runtime.subscribe();
    let mut second = runtime.clone().subscribe();
    for events in [&mut first, &mut second] {
        assert_eq!(start_seq(events)?, Seq::default());
    }
    ping(&runtime, 7)?;
    for events in [&mut first, &mut second] {
        assert_eq!(next(events)?, pong(1, 7));
    }
    Ok(())
}

#[test]
fn a_subscriber_that_falls_behind_resyncs_from_a_fresh_snapshot() -> TestResult {
    let runtime = Runtime::start(RuntimeSetup::default())?;
    let mut events = runtime.subscribe();
    let mut delivered = start_seq(&mut events)?;
    for id in 1..=FLOOD {
        drop(runtime.send(RequestId(id), Command::Runtime(RuntimeCommand::Ping)));
    }
    ping(&runtime, FLOOD + 1)?;
    let last = Seq(FLOOD + 1);
    let resynced = loop {
        match next(&mut events)? {
            Feed::Event(event) => {
                assert_eq!(event.seq, delivered.next());
                delivered = event.seq;
            }
            Feed::Snapshot(snapshot) => break snapshot.seq,
        }
    };
    assert!(delivered < last, "the subscriber was never behind");
    assert_eq!(resynced, last);
    ping(&runtime, FLOOD + 2)?;
    assert_eq!(next(&mut events)?, pong(FLOOD + 2, FLOOD + 2));
    Ok(())
}

#[test]
fn the_runtime_stops_when_every_handle_is_dropped() -> TestResult {
    let runtime = Runtime::start(RuntimeSetup::default())?;
    let copy = runtime.clone();
    let mut events = runtime.subscribe();
    start_seq(&mut events)?;
    drop(runtime);
    ping(&copy, 1)?;
    drop(copy);
    assert_eq!(next(&mut events)?, pong(1, 1));
    assert!(block_on(events.next()).is_none());
    Ok(())
}

#[test]
fn the_runtime_describes_its_commands_with_their_permissions() -> TestResult {
    let runtime = Runtime::start(RuntimeSetup::default())?;
    let describe = Command::Runtime(RuntimeCommand::Describe);
    let (reply, answer) = runtime.send_asking(RequestId(9), describe);
    assert_eq!(block_on(reply)?, Reply::Accepted);
    let krad_protocol::Answer::Catalog(catalog) = block_on(answer)? else {
        return Err("the answer is not the catalog".into());
    };
    assert_eq!(catalog.revision, krad_protocol::ProtocolRevision::CURRENT);
    assert!(catalog
        .commands
        .iter()
        .any(|entry| entry.name == "runtime_describe"));
    Ok(())
}
