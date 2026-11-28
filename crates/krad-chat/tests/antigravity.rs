use krad_chat::{
    antigravity_conversations_in, antigravity_models, harness_health, new_session_id,
    read_antigravity_transcript, start_chat, AntigravityConfig, BusVars, ChatBackend, ChatEvent,
    LiveConfig, LiveEvent, LiveSession, Runner,
};
use krad_domain::{AgentPreset, ChatEntry, HarnessHealth, ModelId, ResumeId, SignIn};
use krad_host::HostLink;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

const PROGRAM: &str = "agy";
const MODEL: &str = "gemini-3.8-flash-low";
const OTHER_MODEL: &str = "gemini-3.8-flash-medium";
const PROMPT: &str = "Reply with exactly: pong";
const EXPECTED: &str = "pong";
const RECALL_PROMPT: &str = "What exact word did you reply with before? Reply with that word only.";
const TIMEOUT: Duration = Duration::from_mins(3);
const EXTENSIONS: [&str; 3] = ["", ".exe", ".cmd"];
const HOME_VARS: [&str; 2] = ["HOME", "USERPROFILE"];

fn find(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .flat_map(|dir| EXTENSIONS.map(|extension| dir.join(format!("{program}{extension}"))))
        .find(|candidate| candidate.is_file())
}

fn config(program: PathBuf) -> AntigravityConfig {
    AntigravityConfig {
        live: live_config(program),
        trusted_commands: Vec::new(),
    }
}

fn live_config(program: PathBuf) -> LiveConfig {
    LiveConfig {
        runner: Runner::Native(program),
        model: ModelId::parse(MODEL),
        cwd: std::env::temp_dir(),
        system_prompt: None,
        effort: None,
        permission_mode: None,
        bus_vars: BusVars::default(),
        usage_budget: std::sync::Arc::default(),
    }
}

fn answer(receiver: &Receiver<ChatEvent>, session: &mut Option<ResumeId>) -> String {
    let mut answer = String::new();
    while let Ok(event) = receiver.recv_timeout(TIMEOUT) {
        match event {
            ChatEvent::Text(text) | ChatEvent::TextDelta(text) => answer.push_str(&text),
            ChatEvent::Session(id) => *session = Some(id),
            ChatEvent::Done => break,
            ChatEvent::Error(error) => {
                assert!(error.is_empty(), "the answer failed: {error}");
                break;
            }
            _ => {}
        }
    }
    answer
}

fn chat_events(sender: std::sync::mpsc::Sender<ChatEvent>) -> impl FnMut(LiveEvent) + Send {
    move |event| {
        if let LiveEvent::Chat(event) = event {
            sender.send(event).unwrap_or_default();
        }
    }
}

#[test]
#[ignore = "runs the real agy CLI"]
fn a_live_antigravity_answers_switches_model_and_resumes_its_conversation() {
    let Some(program) = find(PROGRAM) else {
        unreachable!("{PROGRAM} must be on PATH to run this test");
    };
    let mut session = None;
    let (sender, receiver) = channel();
    let live = start_chat(
        ChatBackend::Antigravity(config(program.clone())),
        &LiveSession::Start(new_session_id()),
        chat_events(sender),
    );
    let Ok(live) = live else {
        unreachable!("agy starts");
    };
    live.send(PROMPT);
    assert!(answer(&receiver, &mut session)
        .to_lowercase()
        .contains(EXPECTED));
    let Some(resume) = session.clone() else {
        unreachable!("agy reports its conversation");
    };
    let Some(other) = ModelId::parse(OTHER_MODEL) else {
        unreachable!("a valid model id");
    };
    live.set_model(&other);
    live.send(RECALL_PROMPT);
    assert!(answer(&receiver, &mut session)
        .to_lowercase()
        .contains(EXPECTED));
    live.stop();
    drop(live);

    let (sender, receiver) = channel();
    let resumed = start_chat(
        ChatBackend::Antigravity(config(program)),
        &LiveSession::Resume(resume.clone()),
        chat_events(sender),
    );
    let Ok(resumed) = resumed else {
        unreachable!("agy starts again");
    };
    resumed.send(RECALL_PROMPT);
    let mut again = Some(resume.clone());
    assert!(answer(&receiver, &mut again)
        .to_lowercase()
        .contains(EXPECTED));
    assert_eq!(again, Some(resume.clone()));
    resumed.stop();

    let Some(home) = HOME_VARS.iter().find_map(std::env::var_os) else {
        unreachable!("a home folder is set");
    };
    let read = read_antigravity_transcript(&HostLink::Local, &PathBuf::from(home), &resume);
    let Ok(entries) = read else {
        unreachable!("agy keeps a transcript of the conversation: {read:?}");
    };
    let asked: Vec<&str> = entries
        .iter()
        .filter_map(|entry| match entry {
            ChatEntry::User { text, .. } => Some(text.as_str()),
            ChatEntry::Event(_) | ChatEntry::Asked(_) => None,
        })
        .collect();
    assert_eq!(asked, [PROMPT, RECALL_PROMPT, RECALL_PROMPT]);
}

#[test]
#[ignore = "runs the real agy CLI"]
fn a_live_antigravity_lists_its_models() {
    let Some(program) = find(PROGRAM) else {
        unreachable!("{PROGRAM} must be on PATH to run this test");
    };
    let models = antigravity_models(&Runner::Native(program), &std::env::temp_dir());
    let Ok(models) = models else {
        unreachable!("agy lists its models");
    };
    assert!(
        models
            .iter()
            .any(|model| model.answers_to(MODEL) && !model.efforts.is_empty()),
        "{models:?}"
    );
}

#[test]
#[ignore = "runs the real agy CLI"]
fn a_live_antigravity_reports_its_version_and_sign_in() {
    let Some(program) = find(PROGRAM) else {
        unreachable!("{PROGRAM} must be on PATH to run this test");
    };
    let health = harness_health(
        &Runner::Native(program),
        &std::env::temp_dir(),
        AgentPreset::Antigravity,
    );
    let HarnessHealth::Found {
        version: Some(_),
        sign_in,
    } = health
    else {
        unreachable!("agy reports its version: {health:?}");
    };
    assert_eq!(sign_in, SignIn::SignedIn);
}

#[test]
#[ignore = "reads the real agy conversation list"]
fn a_live_antigravity_lists_the_conversations_of_a_folder() {
    let Some(home) = HOME_VARS.iter().find_map(std::env::var_os) else {
        unreachable!("a home folder is set");
    };
    let listed = antigravity_conversations_in(
        &HostLink::Local,
        &PathBuf::from(home),
        &std::env::temp_dir(),
    );
    let Ok(listed) = listed else {
        unreachable!("agy's conversation list reads: {listed:?}");
    };
    assert!(
        !listed.is_empty(),
        "the live chat test leaves conversations in the temp folder"
    );
}
