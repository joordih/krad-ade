use super::*;
use crate::test_support::press;
use std::{fs, os::unix::fs::PermissionsExt, path::Path};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Project(PathBuf);
impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn record_input(source: &Path, exe: &Path) -> Result<()> {
    let script = fs::read_to_string(source)?.replace(
        "while IFS= read -r line; do",
        "while IFS= read -r line; do\n    printf '%s\\n' \"$line\" >> \"$0.input\"",
    );
    fs::write(exe, script)?;
    fs::set_permissions(exe, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

fn fixture(root: &Path) -> Result<krad_runtime::RuntimeSetup> {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../krad-chat/tests/fixtures/fake-harness");
    let mut setup = krad_runtime::RuntimeSetup::default();
    for file in ["claude-turn.jsonl", "codex-turn.jsonl", "codex-thread.json"] {
        fs::copy(dir.join(file), root.join(file))?;
    }
    for (agent, name) in [
        (AgentPreset::ClaudeCode, "claude"),
        (AgentPreset::Codex, "codex"),
    ] {
        let exe = root.join(name);
        record_input(&dir.join(name), &exe)?;
        setup
            .settings
            .settings
            .harness_commands
            .insert(agent, exe.to_string_lossy().into_owned());
    }
    let mut env = EnvironmentData::empty(EnvironmentName::new(WORKSPACE.into()));
    env.add_group(root.to_owned(), None);
    setup.environments.state.environments.push(env);
    Ok(setup)
}

fn scene(root: &Path) -> Result<(Box<Runtime<State>>, krad_client::InProcess)> {
    let setup = fixture(root)?;
    let env = setup.environments.state.environments[0].clone();
    let client = krad_client::InProcess::new(krad_runtime::Runtime::start(setup)?);
    let mut state = State::default();
    state.home.bridge = Bridge::for_client(client.clone())?;
    state.home.profile = Load::Ready(Profile {
        environments: vec![env.into()],
        ..Profile::default()
    });
    let mut rt = Box::new(Runtime::new(
        state,
        crate::view,
        (1440., 900.),
        Env::new(true, 1.),
    ));
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.update(|s, tx| s.home.new_chat(tx));
    wait(&mut rt, |rt| rt.find("new-chat-attach").is_some())?;
    Ok((rt, client))
}

fn wait(rt: &mut Runtime<State>, ready: impl Fn(&Runtime<State>) -> bool) -> Result<()> {
    let deadline = Instant::now() + DEADLINE;
    loop {
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.016);
        if ready(rt) {
            return Ok(());
        }
        if Instant::now() > deadline {
            let home = &rt.state.home;
            return Err(format!(
                "timeout on {:?}, {:?}, {:?}",
                home.page,
                home.creation.problem(),
                home.bridge
                    .context_chat()
                    .map(|c| (&c.state.problem, c.tail.len))
            )
            .into());
        }
        std::thread::sleep(Duration::from_millis(8));
    }
}

fn answer(rt: &mut Runtime<State>, agent: AgentPreset, count: usize) -> Result<()> {
    wait(rt, |rt| {
        rt.state.home.bridge.context_chat().is_some_and(|c| {
            c.state.harness == agent
                && !c.state.working
                && c.tail.len == count
                && c.tail
                    .messages
                    .last()
                    .is_some_and(|msg| msg.text.contains("Two tabs rotate"))
        }) && rt.find("chat-send").is_some()
    })
}

fn switch_to(rt: &mut Runtime<State>, agent: AgentPreset) {
    press(rt, "chat-harness");
    press(rt, "start-agent-2");
    press(rt, "start-model-0");
    rt.update(|s, _| s.home.start_chat.follow_chat(agent, None));
    rt.frame(0.);
}

fn send(rt: &mut Runtime<State>, text: &'static str) {
    rt.update(|s, _| s.home.start_chat.draft.replace_text(text));
    rt.frame(0.);
    press(rt, "Send");
}

#[test]
fn claude_to_codex_and_back_transfers_history_once_per_switch() -> Result<()> {
    let project = Project(std::env::temp_dir().join(krad_domain::new_uuid()));
    fs::create_dir(&project.0)?;
    let (mut rt, client) = scene(&project.0)?;
    rt.update(|s, _| s.home.start_chat.follow_chat(AgentPreset::ClaudeCode, None));
    send(&mut rt, "first question");
    answer(&mut rt, AgentPreset::ClaudeCode, 2)?;
    let original = rt.state.home.chat_key().ok_or("missing source")?;
    let session = rt.state.home.tab_session().ok_or("missing session")?.id;
    switch_to(&mut rt, AgentPreset::Codex);
    send(&mut rt, "second question");
    answer(&mut rt, AgentPreset::Codex, 4)?;
    let wire = fs::read_to_string(project.0.join("codex.input"))?;
    assert_eq!(wire.matches("first question").count(), 1);
    assert!(wire.contains("Two tabs rotate"));
    assert!(wire.contains("second question"));
    assert!(rt.find("chat-message-0").is_some());
    assert!(rt.find(&crate::test_support::draft_key(&rt)).is_none());
    rt.settle_all();
    press(&mut rt, "history-2");
    assert!(rt.find("quoted-history").is_some());
    rt.settle_all();
    press(&mut rt, "history-2");
    rt.update(|s, _| s.home.chat.restore_draft("third question".into()));
    rt.frame(0.);
    press(&mut rt, "chat-send");
    answer(&mut rt, AgentPreset::Codex, 6)?;
    let wire = fs::read_to_string(project.0.join("codex.input"))?;
    assert_eq!(wire.matches("first question").count(), 1);
    assert!(wire.contains("third question"));
    switch_to(&mut rt, AgentPreset::ClaudeCode);
    send(&mut rt, "fourth question");
    answer(&mut rt, AgentPreset::ClaudeCode, 8)?;
    let wire = fs::read_to_string(project.0.join("claude.input"))?;
    let last = wire
        .lines()
        .find(|line| line.contains("fourth question"))
        .ok_or("missing return message")?;
    for text in [
        "first question",
        "second question",
        "third question",
        "Previous conversation (",
    ] {
        assert_eq!(last.matches(text).count(), 1, "{text}");
    }
    let saved = rt.state.home.tab_session().ok_or("missing destination")?;
    assert_eq!(saved.id, session);
    assert_eq!(saved.panes.len(), 1);
    assert_eq!(rt.state.home.chat_key().as_ref(), Some(&original));
    let snapshot = client
        .handle()
        .snapshot(krad_protocol::Scope::Runtime)
        .wait_timeout(DEADLINE)?;
    assert_eq!(snapshot.chats.len(), 1);
    assert_eq!(snapshot.chats[0].tail.chat, original);
    assert_eq!(snapshot.environments[0].nodes.len(), 1);
    Ok(())
}

#[test]
fn the_model_picker_of_a_started_chat_hands_it_to_another_agent() -> Result<()> {
    let project = Project(std::env::temp_dir().join(krad_domain::new_uuid()));
    fs::create_dir(&project.0)?;
    let (mut rt, _client) = scene(&project.0)?;
    rt.update(|s, _| s.home.start_chat.follow_chat(AgentPreset::Codex, None));
    send(&mut rt, "first question");
    answer(&mut rt, AgentPreset::Codex, 2)?;
    rt.update(|s, _| s.home.chat.restore_draft("second question".into()));
    rt.frame(0.);
    press(&mut rt, "chat-model");
    press(&mut rt, "chat-agent-0");
    assert_eq!(rt.state.home.start_chat.harness, AgentPreset::ClaudeCode);
    press(&mut rt, "start-model-0");
    press(&mut rt, "Send");
    answer(&mut rt, AgentPreset::ClaudeCode, 4)?;
    let wire = fs::read_to_string(project.0.join("claude.input"))?;
    assert!(wire.contains("first question") && wire.contains("second question"));
    Ok(())
}

#[test]
fn stale_switch_cannot_replace_the_active_chat_or_lose_the_next_turn() -> Result<()> {
    let project = Project(std::env::temp_dir().join(krad_domain::new_uuid()));
    fs::create_dir(&project.0)?;
    let (mut rt, client) = scene(&project.0)?;
    rt.update(|s, _| s.home.start_chat.follow_chat(AgentPreset::ClaudeCode, None));
    send(&mut rt, "original question");
    answer(&mut rt, AgentPreset::ClaudeCode, 2)?;
    let chat = rt.state.home.chat_key().ok_or("missing source")?;
    let result = client
        .handle()
        .handoff(krad_runtime::ChatHandoff {
            chat: chat.clone(),
            source: AgentPreset::ClaudeCode,
            expected_len: 0,
            target: AgentPreset::Codex,
            prompt: krad_domain::Prompt::new("stale", vec![]),
            choice: ChatChoice::default(),
        })
        .wait_timeout(DEADLINE)?;
    assert!(matches!(
        result,
        krad_protocol::Reply::Refused {
            code: krad_protocol::ErrorCode::Busy,
            ..
        }
    ));
    rt.update(|s, _| s.home.chat.restore_draft("still here".into()));
    rt.frame(0.);
    press(&mut rt, "chat-send");
    answer(&mut rt, AgentPreset::ClaudeCode, 4)?;
    assert_eq!(rt.state.home.chat_key(), Some(chat));
    assert!(fs::read_to_string(project.0.join("claude.input"))?.contains("still here"));
    Ok(())
}

fn editor_scene() -> Result<(
    Project,
    Box<Runtime<State>>,
    krad_client::InProcess,
    krad_protocol::AgentRef,
)> {
    let project = Project(std::env::temp_dir().join(krad_domain::new_uuid()));
    fs::create_dir(&project.0)?;
    let (mut rt, client) = scene(&project.0)?;
    rt.update(|s, _| s.home.start_chat.follow_chat(AgentPreset::ClaudeCode, None));
    send(&mut rt, "first question");
    answer(&mut rt, AgentPreset::ClaudeCode, 2)?;
    let original = rt.state.home.chat_key().ok_or("missing source")?;
    rt.update(|s, _| {
        s.home.navigate(Page::Editor);
        s.home
            .editor
            .set_utility_tab(crate::features::editor::UtilityTab::Activity);
        s.home.start_chat.draft.replace_text("Home only");
        s.home.chat.restore_draft("editor draft".into());
    });
    wait(&mut rt, |rt| rt.find("chat-harness").is_some())?;
    Ok((project, rt, client, original))
}

#[test]
fn editor_handoff_keeps_edits_on_the_original_chat_when_creating_another() -> Result<()> {
    let (_project, mut rt, _client, original) = editor_scene()?;
    switch_to(&mut rt, AgentPreset::Codex);
    rt.update(|s, _| s.home.start_chat.draft.replace_text("unsent transfer"));
    press(&mut rt, "editor-chat-new");
    wait(&mut rt, |rt| {
        rt.state.home.chat_key().is_some_and(|k| k != original) && rt.find("chat-send").is_some()
    })?;
    assert_eq!(rt.state.home.chat.draft_text(), "");
    assert_eq!(rt.state.home.start_chat.draft.text, "Home only");
    press(&mut rt, "editor-chat-header");
    press(&mut rt, "editor-chat-row-0");
    wait(&mut rt, |rt| {
        rt.state.home.chat_key().as_ref() == Some(&original) && rt.find("chat-send").is_some()
    })?;
    assert_eq!(rt.state.home.chat.draft_text(), "unsent transfer");
    Ok(())
}

#[test]
fn editor_handoff_keeps_the_chat_and_each_draft() -> Result<()> {
    let (project, mut rt, _client, original) = editor_scene()?;
    switch_to(&mut rt, AgentPreset::Codex);
    assert_eq!(rt.state.home.start_chat.draft.text, "editor draft");
    rt.update(|s, _| s.home.start_chat.draft.replace_text("edited in handoff"));
    press(&mut rt, "Cancel handoff");
    assert_eq!(rt.state.home.chat.draft_text(), "edited in handoff");
    switch_to(&mut rt, AgentPreset::Codex);
    send(&mut rt, "second question");
    answer(&mut rt, AgentPreset::Codex, 4)?;
    assert_eq!(rt.state.home.page, Page::Editor);
    assert_eq!(rt.state.home.chat_key(), Some(original));
    assert_eq!(rt.state.home.start_chat.draft.text, "Home only");
    let wire = fs::read_to_string(project.0.join("codex.input"))?;
    assert_eq!(wire.matches("first question").count(), 1);
    assert!(wire.contains("second question"));
    assert!(!wire.contains("Home only"));
    Ok(())
}

#[test]
fn editor_handoff_routes_transcription_to_the_visible_draft_and_back() -> Result<()> {
    let (_project, mut rt, _client, _original) = editor_scene()?;
    switch_to(&mut rt, AgentPreset::Codex);
    let send = rt.state.home.start_chat.voice.pending_transcript();
    assert!(!rt.state.home.start_chat.can_start(false));
    send.send(Ok("first".into()))?;
    wait(&mut rt, |rt| {
        rt.state.home.start_chat.draft.text == "editor draft first"
    })?;
    let late = rt.state.home.start_chat.voice.pending_transcript();
    press(&mut rt, "Cancel handoff");
    late.send(Ok("second".into()))?;
    wait(&mut rt, |rt| {
        rt.state.home.chat.draft_text() == "editor draft first second"
    })?;
    assert_eq!(rt.state.home.start_chat.draft.text, "Home only");
    Ok(())
}

mod permission;
mod restart;
