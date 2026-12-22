use super::*;
use crate::bus::AgentRef;
use crate::chats::{ChatAskId, ChatPage, ChatState, ChatSummary};
use crate::command::{ErrorCode, RuntimeCommand};
use crate::event::{Event, EventKind, Scope, Snapshot};
use crate::ids::Seq;
use krad_domain::{AgentPreset, AskKind, EnvironmentName, TerminalId};
use std::io::Cursor;

fn terminal_ref(environment: &str, terminal: u64) -> AgentRef {
    AgentRef {
        environment: EnvironmentName::new(environment.to_owned()),
        terminal: TerminalId(terminal),
    }
}

type ExpectedError = fn(&FrameError) -> bool;

fn encoded(frames: &[Frame]) -> Result<Vec<u8>, FrameError> {
    let mut out = Vec::new();
    for frame in frames {
        write_frame(&mut out, frame)?;
    }
    Ok(out)
}

fn framed(body: &[u8]) -> Vec<u8> {
    let mut out = u32::try_from(body.len())
        .unwrap_or(u32::MAX)
        .to_be_bytes()
        .to_vec();
    out.extend_from_slice(body);
    out
}

#[test]
fn frames_round_trip_in_order_and_the_stream_ends_cleanly() -> Result<(), FrameError> {
    let frames = vec![
        Frame::Message(Box::new(Message::Hello(crate::Hello::new("0.3.3")))),
        Frame::Message(Box::new(Message::Subscribe {
            since: Some(Seq(41)),
        })),
        Frame::Message(Box::new(Message::Command {
            id: RequestId(1),
            command: Command::Runtime(RuntimeCommand::Ping),
        })),
        Frame::Message(Box::new(Message::Reply {
            id: RequestId(1),
            reply: Reply::Refused {
                code: ErrorCode::Unsupported,
                message: "unknown".to_owned(),
            },
        })),
        Frame::Message(Box::new(Message::Feed(Box::new(Feed::Snapshot(
            Snapshot {
                scope: Scope::Runtime,
                seq: Seq(1),
                bus: crate::bus::BusSnapshot::default(),
                attention: crate::attention::AttentionSnapshot::default(),
                health: crate::HealthSnapshot::default(),
                usage: crate::UsageSnapshot::default(),
                models: crate::ModelsSnapshot::default(),
                environments: Vec::new(),
                terminals: Vec::new(),
                hosts: Box::default(),
                chats: Vec::new(),
                opencode: crate::OpencodeSnapshot::default(),
                gateway: crate::GatewayState::default(),
                settings: Box::default(),
                git: Vec::new(),
                kraddies: Box::default(),
                runners: Box::default(),
                hosted: Vec::new(),
                problems: Vec::new(),
            },
        ))))),
        Frame::Message(Box::new(Message::Feed(Box::new(Feed::Event(Event {
            seq: Seq(2),
            kind: EventKind::Pong {
                request: RequestId(1),
            },
        }))))),
        Frame::Terminal(TerminalBytes {
            terminal: terminal_ref("main", 42),
            bytes: b"\x1b[31mred\x1b[0m\r\n\xff".to_vec(),
        }),
        Frame::Terminal(TerminalBytes {
            terminal: terminal_ref("staging", 0),
            bytes: Vec::new(),
        }),
    ];
    let mut input = Cursor::new(encoded(&frames)?);
    for frame in &frames {
        assert_eq!(read_frame(&mut input)?.as_ref(), Some(frame));
    }
    assert!(read_frame(&mut input)?.is_none());
    Ok(())
}

#[test]
fn a_message_frame_carries_json() -> Result<(), FrameError> {
    let bytes = encoded(&[Frame::Message(Box::new(Message::Hello(crate::Hello::new(
        "0.3.3",
    ))))])?;
    assert_eq!(bytes[LENGTH_BYTES], FrameKind::Message as u8);
    let expected = format!(
        r#"{{"type":"hello","protocol":1,"revision":{},"build":"0.3.3"}}"#,
        crate::ProtocolRevision::CURRENT.0
    );
    assert_eq!(&bytes[LENGTH_BYTES + 1..], expected.as_bytes());
    Ok(())
}

#[test]
fn a_message_from_a_newer_peer_reads_as_unknown() -> Result<(), FrameError> {
    let mut body = vec![FrameKind::Message as u8];
    body.extend_from_slice(br#"{"type":"pair","code":"1234"}"#);
    let mut input = Cursor::new(framed(&body));
    assert_eq!(
        read_frame(&mut input)?,
        Some(Frame::Message(Box::new(Message::Unknown)))
    );
    Ok(())
}

#[test]
fn a_stream_cut_inside_the_length_or_the_body_is_truncated() -> Result<(), FrameError> {
    let whole = encoded(&[Frame::Terminal(TerminalBytes {
        terminal: terminal_ref("main", 1),
        bytes: b"abc".to_vec(),
    })])?;
    for cut in [2, LENGTH_BYTES, whole.len() - 1] {
        let read = read_frame(&mut Cursor::new(&whole[..cut]));
        assert!(
            matches!(read, Err(FrameError::Truncated)),
            "cut at {cut}: {read:?}"
        );
    }
    Ok(())
}

#[test]
fn a_length_over_the_limit_is_refused_before_reading_the_body() {
    let header = (MAX_FRAME_BYTES + 1).to_be_bytes();
    let read = read_frame(&mut Cursor::new(header));
    assert!(matches!(read, Err(FrameError::TooLarge)));
}

#[test]
fn malformed_bodies_are_refused() {
    let cases: [(&[u8], ExpectedError); 4] = [
        (b"", |error| matches!(error, FrameError::Empty)),
        (b"\x09{}", |error| {
            matches!(error, FrameError::UnknownKind(9))
        }),
        (b"\x02\x00\x00\x01", |error| {
            matches!(error, FrameError::MissingTerminal)
        }),
        (b"\x01{\"type\":\"hello\"", |error| {
            matches!(error, FrameError::Json(_))
        }),
    ];
    for (body, expected) in cases {
        let read = read_frame(&mut Cursor::new(framed(body)));
        assert!(read.as_ref().is_err_and(expected), "{body:?}: {read:?}");
    }
}

#[test]
fn a_runner_terminal_frame_round_trips_with_its_runner() -> Result<(), FrameError> {
    let frame = Frame::RunnerTerminal {
        runner: CloudRunnerId(3),
        bytes: TerminalBytes {
            terminal: terminal_ref("runner", 9),
            bytes: b"ls\r\n".to_vec(),
        },
    };
    let mut written = Vec::new();
    write_frame(&mut written, &frame)?;
    assert_eq!(read_frame(&mut written.as_slice())?, Some(frame));
    Ok(())
}

#[test]
fn terminal_frames_keep_identical_ids_apart_by_environment() -> Result<(), FrameError> {
    let alpha = Frame::Terminal(TerminalBytes {
        terminal: terminal_ref("alpha", 1),
        bytes: b"from-alpha".to_vec(),
    });
    let beta = Frame::Terminal(TerminalBytes {
        terminal: terminal_ref("beta", 1),
        bytes: b"from-beta".to_vec(),
    });
    let mut input = Cursor::new(encoded(&[alpha.clone(), beta.clone()])?);
    assert_eq!(read_frame(&mut input)?, Some(alpha));
    assert_eq!(read_frame(&mut input)?, Some(beta));
    Ok(())
}

#[test]
fn a_message_for_a_runner_carries_the_wrapped_message() -> serde_json::Result<()> {
    let via = Message::ViaRunner {
        runner: CloudRunnerId(2),
        message: Box::new(Message::Subscribe { since: None }),
    };
    let json = serde_json::to_string(&via)?;
    assert_eq!(
        json,
        r#"{"type":"via_runner","runner":2,"message":{"type":"subscribe"}}"#
    );
    assert_eq!(serde_json::from_str::<Message>(&json)?, via);
    Ok(())
}

#[test]
fn an_older_peer_is_not_sent_the_link_asks_it_cannot_read() -> Result<(), Box<dyn std::error::Error>>
{
    const OLDER: ProtocolRevision = ProtocolRevision(10);
    let asked = |ask: u64, kind: AskKind| ChatAsk {
        chat: terminal_ref("main", 1),
        ask: ChatAskId(ask),
        kind,
        can_allow_always: false,
    };
    let link = asked(
        1,
        AskKind::Url {
            agent: "Claude Code".to_owned(),
            message: "Authorize".to_owned(),
            url: "https://login.example.test/x".parse()?,
        },
    );
    let plan = asked(
        2,
        AskKind::Plan {
            plan: "# Plan".to_owned(),
        },
    );
    let event = |ask: &ChatAsk| {
        Message::Feed(Box::new(Feed::Event(Event {
            seq: Seq(3),
            kind: EventKind::ChatAsk(ask.clone()),
        })))
    };
    let via = |message: Message| Message::ViaRunner {
        runner: CloudRunnerId(2),
        message: Box::new(message),
    };
    assert_eq!(event(&link).readable_by(OLDER), None);
    assert_eq!(via(event(&link)).readable_by(OLDER), None);
    for kept in [event(&plan), via(event(&plan))] {
        assert_eq!(kept.clone().readable_by(OLDER), Some(kept));
    }
    let current = event(&link);
    assert_eq!(
        current.clone().readable_by(ProtocolRevision::CURRENT),
        Some(current)
    );

    let empty: Snapshot = serde_json::from_str(r#"{"scope":"runtime","seq":2}"#)?;
    let snapshot = |asks: Vec<ChatAsk>| Snapshot {
        chats: vec![ChatSummary {
            state: ChatState::new(AgentPreset::ClaudeCode),
            tail: ChatPage {
                chat: terminal_ref("main", 1),
                len: 0,
                from: 0,
                messages: Vec::new(),
            },
            asks,
        }],
        ..empty.clone()
    };
    for wrap in [
        |snapshot| Message::Feed(Box::new(Feed::Snapshot(snapshot))),
        |snapshot| Message::Snapshot {
            id: RequestId(4),
            snapshot: Box::new(snapshot),
        },
    ] {
        assert_eq!(
            wrap(snapshot(vec![link.clone(), plan.clone()])).readable_by(OLDER),
            Some(wrap(snapshot(vec![plan.clone()])))
        );
    }
    Ok(())
}
