use super::*;
use krad_client::RuntimeClient;
use krad_protocol::{Command, Reply};

#[test]
fn two_clients_answering_one_permission_restore_the_chat_once() -> Result<()> {
    let project = Project(std::env::temp_dir().join(krad_domain::new_uuid()));
    fs::create_dir(&project.0)?;
    let (mut rt, client) = scene(&project.0)?;
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../krad-runtime/tests/fixtures/fake-harness");
    for name in ["claude-ask-request.jsonl", "claude-ask-answer.jsonl"] {
        fs::copy(dir.join(name), project.0.join(name))?;
    }
    record_input(&dir.join("claude-ask"), &project.0.join("claude"))?;
    rt.update(|s, _| s.home.start_chat.follow_chat(AgentPreset::ClaudeCode, None));
    send(&mut rt, "List it");
    wait(&mut rt, |rt| rt.state.home.bridge.inbox.asks.len() == 1)?;
    let ask = &rt.state.home.bridge.inbox.asks[0];
    let answer = crate::features::chat::permission_commands(ask)
        .into_iter()
        .find(|(label, _)| *label == "Allow once")
        .ok_or("missing answer")?
        .1;
    let terminal = ask.chat.terminal.as_u64();
    rt.update(|s, _| s.home.chat.restore_draft("draft only".into()));
    let original = rt.state.home.chat_key();
    let notice = format!("notice-{WORKSPACE}-{terminal}-Permission");
    let open = format!("open-{notice}");
    press(&mut rt, "Attention");
    rt.settle_all();
    press(&mut rt, &open);
    rt.settle_all();
    assert_eq!(rt.state.home.chat_key(), original);
    assert_eq!(rt.state.home.bridge.inbox.asks.len(), 1);
    assert_eq!(rt.state.home.bridge.inbox.badge, 1);
    let other = client.clone();
    let first = client
        .handle()
        .send(client.next_request(), Command::Chat(answer.clone()));
    let second = other
        .handle()
        .send(other.next_request(), Command::Chat(answer.clone()));
    let replies = [
        first.wait_timeout(DEADLINE)?,
        second.wait_timeout(DEADLINE)?,
    ];
    assert_eq!(
        replies
            .iter()
            .filter(|r| matches!(r, Reply::Accepted))
            .count(),
        1
    );
    wait(&mut rt, |rt| {
        let bridge = &rt.state.home.bridge;
        bridge.inbox.asks.is_empty()
            && bridge.context_chat().is_some_and(|chat| {
                chat.asks.is_empty()
                    && !chat.state.working
                    && chat
                        .tail
                        .messages
                        .last()
                        .is_some_and(|m| m.text.contains("Listed the folder."))
            })
    })?;
    rt.settle_all();
    assert!(rt.find("chat-draft").is_some());
    press(&mut rt, "Attention");
    rt.settle_all();
    assert!(rt.find("live-attention").is_some());
    assert!(rt.find(&open).is_none());
    assert!(!rt.state.home.bridge.answer_notice(answer));
    assert_eq!(rt.state.home.chat.draft_text(), "draft only");
    let wire = fs::read_to_string(project.0.join("claude.input"))?;
    assert_eq!(wire.matches(r#""request_id":"ask-1""#).count(), 1);
    assert!(!wire.contains("draft only"));
    Ok(())
}
