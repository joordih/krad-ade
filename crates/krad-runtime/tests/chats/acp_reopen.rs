use super::acp_support::{
    acp_start, folder, main_name, resume, runtime_with, script, set_var, settings_for,
    CONFIG_HOME_VAR, PROCESS_ENV, WAIT,
};
use super::chat_support::{chat, Ask as _, ChatFeed, TestResult};
use krad_chat::LiveSession;
use krad_domain::{
    AgentPreset, AnswerPart, ChatEntry, ChatEvent, EnvironmentData, Prompt, ToolKind,
};
use krad_protocol::{ChatCommand, Command, Reply};
use std::sync::PoisonError;
use std::time::{Duration, Instant};

const SCRIPT: &str = "tests/fixtures/fake-harness/acp-child-after-resume";
const SESSION: &str = "sess_reopen";

#[test]
fn a_new_row_after_resuming_lands_in_the_completed_answer_and_keeps_its_output() -> TestResult {
    let mut process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let config = folder("acp-reopen-config")?;
    set_var(&mut process_env, CONFIG_HOME_VAR, &config.0);
    let (script_path, agent) = script(SCRIPT)?;
    let runtime = runtime_with(
        settings_for(agent.clone())?,
        EnvironmentData::empty(main_name()),
        None,
    )?;
    let mut feed = ChatFeed::follow(&runtime)?;
    let id = chat(1);
    let file = krad_store::acp_transcript_file(&id.environment, id.terminal)
        .ok_or("the transcript path is known")?;
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let entries = [
        ChatEntry::User {
            text: "Earlier question".to_owned(),
            preset: AgentPreset::Acp(agent.id),
            model: None,
            images: Vec::new(),
        },
        ChatEntry::Event(ChatEvent::TextDelta("Earlier answer".to_owned())),
        ChatEntry::Event(ChatEvent::Done),
    ];
    let mut lines = String::new();
    for entry in &entries {
        lines.push_str(&serde_json::to_string(entry)?);
        lines.push('\n');
    }
    std::fs::write(&file, lines)?;
    runtime.open_chat(
        id.clone(),
        acp_start(
            script_path,
            agent,
            config.0.clone(),
            LiveSession::Resume(resume(SESSION)?),
        ),
    );
    feed.until_chat(&id, |mirror| {
        mirror.messages.len() == 2 && !mirror.messages[1].running
    })?;
    assert_eq!(
        runtime.send_now(Command::Chat(ChatCommand::Send {
            chat: id.clone(),
            prompt: Prompt::from("Next question"),
        }))?,
        Reply::Accepted
    );
    feed.until_chat(&id, |mirror| {
        if mirror.state.working || mirror.messages.len() != 4 || mirror.messages[3].running {
            return false;
        }
        let answer = &mirror.messages[3];
        let Some(tool) = answer.parts.iter().find_map(|part| match part {
            AnswerPart::Tool(call) if call.name == "Fresh child" => Some(call),
            _ => None,
        }) else {
            return false;
        };
        if tool.kind != ToolKind::Subagent || !tool.summary.ends_with("Finished") {
            return false;
        }
        tool.id
            .as_ref()
            .and_then(|id| answer.tool_outputs.get(id))
            .is_some_and(|output| output.text == "child says hi")
    })?;
    let deadline = Instant::now() + WAIT;
    loop {
        let kept = krad_store::read_acp_transcript(&file).unwrap_or_default();
        let kept_output = kept.iter().any(|entry| {
            matches!(
                entry,
                ChatEntry::Event(ChatEvent::ToolOutput { output, .. })
                    if output.text == "child says hi"
            )
        });
        if kept_output {
            break;
        }
        if Instant::now() >= deadline {
            return Err("the new row's output never reached the transcript".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let summary = runtime.chat_snapshot(&id)?;
    assert!(!summary.state.working);
    Ok(())
}
