use super::*;
use krad_domain::{new_session_id, AcpWanted, ChatMessage, LiveSession, Speaker};
use krad_protocol::{ChatCommand, ChatOpen};
use rune::{Key, KeyEvent, KeyPlatform, Mods};

fn wait(rt: &mut Runtime<State>, key: &str) {
    let started = Instant::now();
    loop {
        rt.update(|s, tx| {
            crate::poll(s, 0., tx);
        });
        rt.frame(0.016);
        if rt.find(key).is_some() {
            break;
        }
        assert!(started.elapsed() < DEADLINE, "missing {key}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn conversation(
) -> Result<(Runtime<State>, crate::features::palette::TestProject), Box<dyn std::error::Error>> {
    let project =
        crate::features::palette::TestProject::new(&krad_domain::new_uuid(), &["example.rs"])?;
    let (Setup { mut rt, index, .. }, client) = setup_with_client(&project.0)?;
    wait(&mut rt, "chat-composer");
    let chat = rt.state.home.chat_key().ok_or("missing chat")?;
    rt.update(|s, tx| {
        s.home.new_chat(tx);
        s.home.poll(tx);
    });
    let snapshot = || {
        client
            .handle()
            .snapshot(krad_protocol::Scope::Runtime)
            .wait_timeout(DEADLINE)
    };
    if snapshot()?.chats.iter().any(|c| c.tail.chat == chat) {
        crate::runtime::chat::commands::submit(&client, ChatCommand::Close { chat: chat.clone() })?;
    }
    let messages = (0..350)
        .map(|i| {
            ChatMessage::new(
                Speaker::Assistant,
                match i {
                    18 => "Café near Barcelona".into(),
                    335 => "Local preview".into(),
                    _ => format!("Line {i}"),
                },
            )
        })
        .collect();
    let start = ChatOpen {
        harness: AgentPreset::Gateway,
        model: None,
        effort: None,
        permission_mode: None,
        mcp_servers: None,
        acp: AcpWanted::default(),
        session: LiveSession::Start(new_session_id()),
        messages,
        notices: Vec::new(),
    };
    crate::runtime::chat::commands::submit(
        &client,
        ChatCommand::Open {
            chat: chat.clone(),
            start: Box::new(start),
        },
    )?;
    assert_eq!(
        snapshot()?
            .chats
            .iter()
            .find(|c| c.tail.chat == chat)
            .map(|c| c.tail.len),
        Some(350)
    );
    rt.update(|s, _| s.home.open_in_group(0, index));
    rt.set_key_platform(KeyPlatform::Mac);
    rt.set_strict_keys(true);
    wait(&mut rt, "chat-message-349");
    rt.update(|s, tx| {
        s.home.chat.restore_draft("do not send".into());
        tx.focus("chat-draft", false);
    });
    rt.frame(0.016);
    Ok((*rt, project))
}

fn find(rt: &mut Runtime<State>, text: &str) {
    rt.update(|s, tx| {
        assert!(crate::on_key(
            s,
            &KeyEvent {
                key: Key::Command('f'),
                mods: Mods {
                    cmd: true,
                    ..Mods::default()
                }
            },
            tx
        ));
    });
    rt.frame(0.016);
    rt.key(KeyEvent {
        key: Key::Text(text.into()),
        mods: Mods::default(),
    });
    wait(rt, "palette-item-0");
}

#[test]
fn find_in_chat_opens_an_older_message_without_sending_the_draft(
) -> Result<(), Box<dyn std::error::Error>> {
    let (mut rt, _project) = conversation()?;
    find(&mut rt, "CAFÉ barce");
    assert!(rt.find("palette-item-1").is_none());
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    wait(&mut rt, "chat-message-18");
    assert!(rt.find("chat-paged").is_some());
    assert!(rt.find("chat-message-349").is_none());
    assert_eq!(rt.state.home.chat.draft_text(), "do not send");
    assert!(!rt.state.palette.open);
    assert_eq!(
        crate::test_support::focused(&rt).as_deref(),
        Some("chat-draft")
    );
    Ok(())
}

#[test]
fn cancel_chat_search_keeps_the_live_page_and_draft() -> Result<(), Box<dyn std::error::Error>> {
    let (mut rt, _project) = conversation()?;
    find(&mut rt, "local pre");
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    rt.frame(0.016);
    assert!(!rt.state.palette.open);
    assert_eq!(
        crate::test_support::focused(&rt).as_deref(),
        Some("chat-draft")
    );
    assert!(rt.find("chat-message-349").is_some());
    assert_eq!(rt.state.home.chat.draft_text(), "do not send");
    Ok(())
}

#[test]
fn command_palette_click_finds_loaded_text_and_keeps_the_chat_active(
) -> Result<(), Box<dyn std::error::Error>> {
    let (mut rt, _project) = conversation()?;
    let original = rt.state.home.chat_key();
    rt.update(crate::shell::commands::open_palette);
    rt.frame(0.016);
    rt.key(KeyEvent {
        key: Key::Text("local pre".into()),
        mods: Mods::default(),
    });
    wait(&mut rt, "palette-group-In this chat");
    crate::test_support::press(&mut rt, "palette-item-0");
    wait(&mut rt, "chat-message-335");
    assert_eq!(rt.state.home.chat_key(), original);
    assert!(!rt.state.palette.open);
    assert!(rt.find("chat-paged").is_none());
    assert_eq!(rt.state.home.chat.draft_text(), "do not send");
    Ok(())
}

#[test]
fn palette_opens_find_in_chat_and_arrows_choose_an_earlier_match(
) -> Result<(), Box<dyn std::error::Error>> {
    let (mut rt, _project) = conversation()?;
    rt.update(crate::shell::commands::open_palette);
    rt.frame(0.016);
    rt.key(KeyEvent {
        key: Key::Text("Find in chat".into()),
        mods: Mods::default(),
    });
    wait(&mut rt, "palette-item-0");
    let press = |rt: &mut Runtime<State>, key| {
        rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        rt.frame(0.016);
    };
    press(&mut rt, Key::Enter);
    assert!(rt.state.palette.open);
    assert_eq!(rt.state.palette.query.text, "");
    press(&mut rt, Key::Text("Line 10".into()));
    wait(&mut rt, "palette-group-In this chat");
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    wait(&mut rt, "chat-message-108");
    assert_eq!(rt.state.home.chat.draft_text(), "do not send");
    assert!(!rt.state.palette.open);
    Ok(())
}

#[test]
fn find_in_chat_limits_matches_and_closes_on_session_change(
) -> Result<(), Box<dyn std::error::Error>> {
    let (mut rt, _project) = conversation()?;
    find(&mut rt, "line");
    assert!(rt.find("palette-item-11").is_some());
    assert!(rt.find("palette-item-12").is_none());
    let original = rt.state.home.chat_key();
    rt.update(|s, tx| {
        let next = usize::from(s.home.session == Some(0));
        s.home.open_in_group(0, next);
        crate::poll(s, 0., tx);
    });
    rt.frame(0.016);
    assert_ne!(rt.state.home.chat_key(), original);
    assert!(!rt.state.palette.open);
    assert_ne!(rt.state.home.chat.draft_text(), "do not send");
    Ok(())
}

#[test]
fn saved_search_reads_older_turns_and_returns_to_latest_without_writes(
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::runtime::profile::{Group, Transcript};
    let project =
        crate::features::palette::TestProject::new(&krad_domain::new_uuid(), &["example.rs"])?;
    let path = project.0.join("saved.jsonl");
    let mut bytes = Vec::new();
    for i in 0..350 {
        let entry = krad_domain::ChatEntry::User {
            text: if i == 18 {
                "Ancient lighthouse".into()
            } else {
                format!("Turn {i}")
            },
            preset: AgentPreset::ClaudeCode,
            model: None,
            images: Vec::new(),
        };
        serde_json::to_writer(&mut bytes, &entry)?;
        bytes.push(b'\n');
    }
    std::fs::write(&path, &bytes)?;
    let modified = path.metadata()?.modified()?;
    let mut session = crate::features::session::header::tests::session();
    session.panes[1].transcript = Some(Transcript::Acp(path.clone()));
    let mut state = State::default();
    state.home.bridge = Bridge::disconnected();
    state.home.profile = Load::Ready(Profile {
        environments: vec![Environment {
            local: true,
            id: WORKSPACE.into(),
            groups: vec![Group {
                root: project.0.clone(),
                sessions: vec![session],
                ..Group::default()
            }],
            ..Environment::default()
        }],
        ..Profile::default()
    });
    state.home.open_in_group(0, 0);
    let mut rt = Runtime::new(
        state,
        crate::view,
        (1440., 900.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_key_platform(KeyPlatform::Mac);
    rt.set_strict_keys(true);
    let latest = format!("chat-message-{}", usize::MAX - 1);
    wait(&mut rt, &latest);
    find(&mut rt, "turn");
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    rt.frame(0.016);
    assert!(!rt.state.palette.open);
    assert!(rt.find(&latest).is_some());
    find(&mut rt, "ancient light");
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    wait(&mut rt, "chat-paged");
    let question = usize::MAX - 2 * (350 - 18);
    wait(&mut rt, &format!("chat-message-{question}"));
    assert!(rt.find(&latest).is_none());
    assert!(rt
        .state
        .home
        .detail
        .saved_page()
        .is_some_and(|p| p.messages.len() <= 48));
    crate::test_support::press(&mut rt, "chat-latest");
    wait(&mut rt, &latest);
    assert!(rt.state.home.bridge.read_only());
    assert_eq!(std::fs::read(&path)?, bytes);
    assert_eq!(path.metadata()?.modified()?, modified);
    Ok(())
}
