use super::*;
use crate::runtime::connection::{connect_in, Connection};
use krad_store::{settings_file_in, LayoutFile};
use serde_json::{json, Value};

const FIRST_REPLY: &str = "Two tabs rotate at once.\n\n```rust\nlet tab = 2;\n```";
const MODEL: &str = "gpt-5-codex";
const THREAD: &str = "019a3c5e-7b21-7d40-9c1e-5f2a8b6d4e10";

fn install(root: &Path) -> Result<()> {
    let setup = fixture(root)?;
    fs::write(root.join("original-question.txt"), "Question")?;
    fs::write(
        settings_file_in(root),
        serde_json::to_vec(&setup.settings.settings)?,
    )?;
    fs::write(
        LayoutFile::State.path_in(root),
        serde_json::to_vec(&setup.environments.state)?,
    )?;
    let recording = root.join("claude-turn.jsonl");
    let reply = serde_json::to_string(FIRST_REPLY)?;
    fs::write(
        &recording,
        fs::read_to_string(&recording)?.replace(r#""Two tabs rotate at once.""#, &reply),
    )?;
    let codex = root.join("codex");
    let script = fs::read_to_string(&codex)?.replace(
        "        turn/start)",
        r#"        thread/turns/list)
            printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "$id" "$(cat "$recording/history.json")" ;;
        turn/start)"#,
    );
    fs::write(codex, script)?;
    Ok(())
}

fn open(root: &Path) -> Result<(Connection, Runtime<State>)> {
    let deadline = Instant::now() + DEADLINE;
    let connection = loop {
        if let Some(connection) = connect_in(root)? {
            break connection;
        }
        if Instant::now() >= deadline {
            return Err("old runtime still holds profile".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let mut state = State::default();
    state.home.bridge = Bridge::for_client(connection.client.clone())?;
    state.home.profile = Load::Ready(crate::runtime::profile::read_layout(root)?.0.into());
    let mut rt = Runtime::new(state, crate::view, (1440., 900.), Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    Ok((connection, rt))
}

// Replay exactly the text the receiving CLI saw, without any in-memory chat state.
fn save_turn(root: &Path) -> Result<()> {
    let wire = fs::read_to_string(root.join("codex.input"))?;
    let request = wire
        .lines()
        .filter_map(|s| serde_json::from_str::<Value>(s).ok())
        .find(|v| v["method"] == "turn/start")
        .ok_or("no Codex turn")?;
    let text = request["params"]["input"][0]["text"]
        .as_str()
        .ok_or("no handoff prompt")?;
    assert!(text.contains("original-question.txt"));
    assert!(text.ends_with("continue here"));
    let history = json!({"data":[{"items":[
        {"type":"userMessage","content":[{"type":"text","text":text}]},
        {"type":"agentMessage","id":"msg_0","text":"Two tabs rotate at once."}
    ]}]});
    fs::write(root.join("history.json"), serde_json::to_vec(&history)?)?;
    Ok(())
}

#[test]
fn restarting_after_handoff_restores_the_same_chat_and_provider_history() -> Result<()> {
    let project = Project(std::env::temp_dir().join(krad_domain::new_uuid()));
    let root = &project.0;
    fs::create_dir(root)?;
    install(root)?;
    let (connection, mut rt) = open(root)?;
    rt.update(|s, tx| s.home.new_chat(tx));
    wait(&mut rt, |rt| rt.find("new-chat-attach").is_some())?;
    rt.update(|s, _| s.home.start_chat.follow_chat(AgentPreset::ClaudeCode, None));
    send(&mut rt, "original-question.txt");
    answer(&mut rt, AgentPreset::ClaudeCode, 2)?;
    let key = rt.state.home.chat_key().ok_or("missing chat")?;
    let session = rt.state.home.tab_session().ok_or("missing session")?.id;
    press(&mut rt, "chat-harness");
    press(&mut rt, "start-harness-1");
    let model = krad_domain::ModelId::parse(MODEL).ok_or("invalid model")?;
    rt.update(|s, _| s.home.start_chat.choice = Some(model.clone()));
    send(&mut rt, "continue here");
    answer(&mut rt, AgentPreset::Codex, 4)?;
    drop(rt);
    drop(connection);
    save_turn(root)?;
    let (reopened, mut rt) = open(root)?;
    let file = LayoutFile::State.path_in(root);
    let before = fs::read(&file)?;
    let layout = crate::runtime::profile::read_layout(root)?.0;
    let env = &layout.state.environments[0];
    assert_eq!(env.nodes.len(), 1);
    let node = &env.nodes[0];
    assert_eq!(node.id, key.terminal);
    assert_eq!(node.harness, Some(AgentPreset::Codex));
    assert_eq!(node.choice.model, Some(model));
    assert_eq!(
        node.resume.as_ref().map(krad_domain::ResumeId::as_str),
        Some(THREAD)
    );
    rt.update(|s, _| s.home.open_in_group(0, 0));
    answer(&mut rt, AgentPreset::Codex, 2)?;
    rt.settle_all();
    assert_eq!(rt.state.home.chat_key().as_ref(), Some(&key));
    assert_eq!(
        rt.state
            .home
            .tab_session()
            .ok_or("missing reopened session")?
            .id,
        session
    );
    assert!(rt.find("history-0").is_some());
    assert!(rt.find("restored-turn-0").is_some());
    assert!(rt.find("restored-turn-1").is_some());
    let wire = fs::read_to_string(root.join("codex.input"))?;
    assert_eq!(wire.matches("turn/start").count(), 1);
    assert!(wire
        .lines()
        .any(|line| line.contains("thread/turns/list") && line.contains(THREAD)));
    reopened.client.handle().settle().wait_timeout(DEADLINE)?;
    assert_eq!(fs::read(file)?, before);
    verify_restored_reply(&mut rt, root)?;
    assert_eq!(rt.state.home.chat_key(), Some(key));
    Ok(())
}

fn verify_restored_reply(rt: &mut Runtime<State>, root: &Path) -> Result<()> {
    assert!(rt.find("code-0-1-1").is_some());
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    press(rt, "copy-restored-reply-1");
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some(FIRST_REPLY)
    );
    assert!(rt.find("copied-reply-1").is_none());
    assert!(rt.find("copied-restored-reply-1").is_some());
    press(rt, "restored-prompt-0");
    assert_eq!(rt.state.home.page, Page::Editor);
    wait(rt, |rt| {
        rt.state
            .home
            .editor
            .selected_path()
            .is_some_and(|p| p.ends_with("original-question.txt"))
    })?;
    rt.update(|s, _| s.home.navigate(Page::Session));
    wait(rt, |rt| rt.find("chat-harness").is_some())?;
    press(rt, "chat-harness");
    press(rt, "start-harness-0");
    send(rt, "back to Claude");
    answer(rt, AgentPreset::ClaudeCode, 4)?;
    let wire = fs::read_to_string(root.join("claude.input"))?;
    let last = wire
        .lines()
        .find(|line| line.contains("back to Claude"))
        .ok_or("missing return prompt")?;
    for text in [
        "original-question.txt",
        "continue here",
        "let tab = 2;",
        "Previous conversation (",
    ] {
        assert_eq!(last.matches(text).count(), 1, "{text}");
    }
    Ok(())
}
