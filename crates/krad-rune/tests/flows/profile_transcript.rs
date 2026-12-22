use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use krad_domain::{new_uuid, ChatMessage, ResumeId, Speaker};

use super::Transcript;

const CLAUDE_PROJECT: &str = "-tmp-krad-rune-project";
const USER_PROMPT: &str = "Rename the parser module";
const ASSISTANT_ANSWER: &str = "Renamed it to reader.";
const META_TEXT: &str = "Caveat: this line is meta";
const GATEWAY_PROMPT: &str = "Explain the scheduler";
const GATEWAY_ANSWER: &str = "It runs automations on a clock.";

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> std::io::Result<Self> {
        let root = std::env::temp_dir().join(format!("krad-rune-transcript-{name}-{}", new_uuid()));
        fs::create_dir_all(&root)?;
        Ok(Self(root))
    }

    fn home(&self) -> std::io::Result<PathBuf> {
        let home = self.0.join("home");
        fs::create_dir_all(&home)?;
        Ok(home)
    }

    fn sessions(&self) -> std::io::Result<PathBuf> {
        let sessions = self.0.join("gateway-sessions");
        fs::create_dir_all(&sessions)?;
        Ok(sessions)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap_or_default();
    }
}

type Snapshot = BTreeMap<PathBuf, (Option<Vec<u8>>, Option<SystemTime>)>;

fn snapshot(root: &Path) -> std::io::Result<Snapshot> {
    let mut seen = Snapshot::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            let metadata = fs::metadata(&path)?;
            let modified = metadata.modified().ok();
            if metadata.is_dir() {
                seen.insert(path.clone(), (None, modified));
                pending.push(path);
            } else {
                seen.insert(path.clone(), (Some(fs::read(&path)?), modified));
            }
        }
    }
    Ok(seen)
}

fn resume() -> ResumeId {
    krad_domain::new_session_id()
}

fn lines(records: &[serde_json::Value]) -> String {
    let mut lines = String::new();
    for record in records {
        lines.push_str(&record.to_string());
        lines.push('\n');
    }
    lines
}

fn claude_file(home: &Path, resume: &ResumeId) -> PathBuf {
    home.join(".claude")
        .join("projects")
        .join(CLAUDE_PROJECT)
        .join(format!("{resume}.jsonl"))
}

fn write_claude(home: &Path, resume: &ResumeId) -> std::io::Result<()> {
    let file = claude_file(home, resume);
    fs::create_dir_all(
        file.parent()
            .ok_or_else(|| std::io::Error::other("no project"))?,
    )?;
    let records = [
        serde_json::json!({
            "type": "user",
            "isMeta": true,
            "uuid": new_uuid(),
            "message": { "role": "user", "content": META_TEXT },
        }),
        serde_json::json!({
            "type": "user",
            "uuid": new_uuid(),
            "message": { "role": "user", "content": USER_PROMPT },
        }),
        serde_json::json!({
            "type": "assistant",
            "uuid": new_uuid(),
            "message": {
                "id": "msg_1",
                "role": "assistant",
                "content": [{ "type": "text", "text": ASSISTANT_ANSWER }],
            },
        }),
    ];
    fs::write(file, lines(&records))
}

fn write_gateway(sessions: &Path, resume: &ResumeId) -> std::io::Result<()> {
    let records = [
        serde_json::json!({ "kind": "model", "model": "claude-sonnet-5-5", "vendor": "anthropic" }),
        serde_json::json!({ "kind": "message", "role": "user", "text": GATEWAY_PROMPT }),
        serde_json::json!({
            "kind": "message",
            "role": "assistant",
            "blocks": [{ "type": "text", "text": GATEWAY_ANSWER }],
            "stop": "finished",
        }),
    ];
    fs::write(sessions.join(format!("{resume}.jsonl")), lines(&records))
}

fn said(messages: &[std::sync::Arc<ChatMessage>], speaker: Speaker, text: &str) -> bool {
    messages
        .iter()
        .any(|message| message.speaker == speaker && message.text.contains(text))
}

fn speakers(messages: &[std::sync::Arc<ChatMessage>]) -> Vec<Speaker> {
    messages.iter().map(|message| message.speaker).collect()
}

#[test]
fn claude_transcript_reads_the_conversation_in_order() -> std::io::Result<()> {
    let scratch = Scratch::new("claude")?;
    let (home, sessions) = (scratch.home()?, scratch.sessions()?);
    let resume = resume();
    write_claude(&home, &resume)?;

    let messages = Transcript::Claude(resume)
        .read_in(&home, &sessions)?
        .messages;

    assert_eq!(speakers(&messages), vec![Speaker::User, Speaker::Assistant]);
    assert!(said(&messages, Speaker::User, USER_PROMPT));
    assert!(said(&messages, Speaker::Assistant, ASSISTANT_ANSWER));
    assert!(!messages
        .iter()
        .any(|message| message.text.contains(META_TEXT)));
    Ok(())
}

#[test]
fn claude_transcript_finds_the_file_in_any_project() -> std::io::Result<()> {
    let scratch = Scratch::new("claude-projects")?;
    let (home, sessions) = (scratch.home()?, scratch.sessions()?);
    fs::create_dir_all(home.join(".claude").join("projects").join("-other-project"))?;
    let resume = resume();
    write_claude(&home, &resume)?;

    let messages = Transcript::Claude(resume)
        .read_in(&home, &sessions)?
        .messages;

    assert!(said(&messages, Speaker::Assistant, ASSISTANT_ANSWER));
    Ok(())
}

#[test]
fn claude_transcript_ignores_other_conversations() -> std::io::Result<()> {
    let scratch = Scratch::new("claude-other")?;
    let (home, sessions) = (scratch.home()?, scratch.sessions()?);
    write_claude(&home, &resume())?;

    let messages = Transcript::Claude(resume())
        .read_in(&home, &sessions)?
        .messages;

    assert_eq!(messages.len(), 0);
    Ok(())
}

#[test]
fn claude_transcript_without_a_claude_folder_is_empty() -> std::io::Result<()> {
    let scratch = Scratch::new("claude-missing")?;
    let (home, sessions) = (scratch.home()?, scratch.sessions()?);

    let messages = Transcript::Claude(resume())
        .read_in(&home, &sessions)?
        .messages;

    assert_eq!(messages.len(), 0);
    assert!(!home.join(".claude").exists());
    Ok(())
}

#[test]
fn claude_transcript_reads_without_writing() -> std::io::Result<()> {
    let scratch = Scratch::new("claude-untouched")?;
    let (home, sessions) = (scratch.home()?, scratch.sessions()?);
    let resume = resume();
    write_claude(&home, &resume)?;
    let before = snapshot(&scratch.0)?;

    Transcript::Claude(resume).read_in(&home, &sessions)?;

    assert_eq!(snapshot(&scratch.0)?, before);
    Ok(())
}

#[test]
fn gateway_transcript_reads_the_conversation_in_order() -> std::io::Result<()> {
    let scratch = Scratch::new("gateway")?;
    let (home, sessions) = (scratch.home()?, scratch.sessions()?);
    let resume = resume();
    write_gateway(&sessions, &resume)?;
    let transcript = Transcript::Gateway {
        root: scratch.0.join("project"),
        resume,
    };

    let messages = transcript.read_in(&home, &sessions)?.messages;

    assert_eq!(speakers(&messages), vec![Speaker::User, Speaker::Assistant]);
    assert!(said(&messages, Speaker::User, GATEWAY_PROMPT));
    assert!(said(&messages, Speaker::Assistant, GATEWAY_ANSWER));
    Ok(())
}

#[test]
fn gateway_transcript_without_its_session_file_is_empty() -> std::io::Result<()> {
    let scratch = Scratch::new("gateway-missing")?;
    let (home, sessions) = (scratch.home()?, scratch.sessions()?);
    write_gateway(&sessions, &resume())?;
    let transcript = Transcript::Gateway {
        root: scratch.0.join("project"),
        resume: resume(),
    };

    let messages = transcript.read_in(&home, &sessions)?.messages;

    assert_eq!(messages.len(), 0);
    Ok(())
}

#[test]
fn gateway_transcript_without_a_sessions_folder_is_empty() -> std::io::Result<()> {
    let scratch = Scratch::new("gateway-no-folder")?;
    let home = scratch.home()?;
    let sessions = scratch.0.join("gateway-sessions");
    let transcript = Transcript::Gateway {
        root: scratch.0.join("project"),
        resume: resume(),
    };

    let messages = transcript.read_in(&home, &sessions)?.messages;

    assert_eq!(messages.len(), 0);
    assert!(!sessions.exists());
    Ok(())
}

#[test]
fn gateway_transcript_reads_without_writing() -> std::io::Result<()> {
    let scratch = Scratch::new("gateway-untouched")?;
    let (home, sessions) = (scratch.home()?, scratch.sessions()?);
    let resume = resume();
    write_gateway(&sessions, &resume)?;
    let before = snapshot(&scratch.0)?;
    let transcript = Transcript::Gateway {
        root: scratch.0.join("project"),
        resume,
    };

    transcript.read_in(&home, &sessions)?;

    assert_eq!(snapshot(&scratch.0)?, before);
    Ok(())
}

#[test]
fn claude_pages_keep_whole_turns_across_blocks_and_skip_a_partial_last_line() -> std::io::Result<()>
{
    let scratch = Scratch::new("paged-claude")?;
    let home = scratch.home()?;
    let id = resume();
    write_claude(&home, &id)?;
    let file = claude_file(&home, &id);
    let mut records = fs::read_to_string(&file)?;
    let long = "α".repeat(40_000);
    for index in 1..=50 {
        records.push_str(&lines(&[
            serde_json::json!({"type":"user","message":{"role":"user","content":format!("ask-{index}")}}),
            serde_json::json!({"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":if index == 49 {long.clone()} else {format!("answer-{index}")}}]}}),
        ]));
    }
    records.push_str(r#"{"type":"user","message":{"role":"user","content":"unfinished"}}"#);
    fs::write(&file, records)?;
    let before = snapshot(&scratch.0)?;
    let mut page = Transcript::Claude(id).read_in(&home, &scratch.0)?;
    assert_eq!(page.messages.len(), 48);
    assert_eq!(page.messages[0].text, "ask-27");
    assert_eq!(page.messages[45].text, long);
    assert_eq!(page.messages[47].text, "answer-50");
    let saved = std::sync::Arc::clone(&page.messages[45]);
    page = page.earlier().map_err(std::io::Error::other)?;
    assert_eq!(page.messages.len(), 96);
    assert!(std::sync::Arc::ptr_eq(&saved, &page.messages[93]));
    assert_eq!(page.messages[0].text, "ask-3");
    page = page.earlier().map_err(std::io::Error::other)?;
    assert!(!page.has_more());
    assert_eq!(page.messages.len(), 102);
    assert_eq!(page.messages[0].text, USER_PROMPT);
    for i in 1..=50 {
        assert_eq!(page.messages[i * 2].text, format!("ask-{i}"));
    }
    assert_eq!(snapshot(&scratch.0)?, before);
    Ok(())
}

#[test]
fn gateway_rewinds_keep_discarded_turns_out_of_earlier_pages() -> std::io::Result<()> {
    let scratch = Scratch::new("rewind")?;
    let sessions = scratch.sessions()?;
    let id = resume();
    let mut records = Vec::new();
    for index in 0..40 {
        records.push(
            serde_json::json!({"kind":"message","role":"user","text":format!("old-{index}")}),
        );
    }
    records.push(serde_json::json!({"kind":"rewound","prompt":2}));
    for index in 0..27 {
        records.push(
            serde_json::json!({"kind":"message","role":"user","text":format!("new-{index}")}),
        );
    }
    fs::write(sessions.join(format!("{id}.jsonl")), lines(&records))?;
    let page = Transcript::Gateway {
        root: scratch.0.clone(),
        resume: id,
    }
    .read_in(&scratch.0, &sessions)?;
    assert_eq!(page.messages.len(), 48);
    assert_eq!(page.messages[0].text, "new-3");
    let page = page.earlier().map_err(std::io::Error::other)?;
    assert!(!page.has_more());
    assert_eq!(page.messages.len(), 58);
    assert_eq!(page.messages[2].text, "old-1");
    assert_eq!(page.messages[4].text, "new-0");
    Ok(())
}

#[test]
fn acp_only_decodes_the_requested_page_and_rejects_a_truncated_prefix() -> std::io::Result<()> {
    let scratch = Scratch::new("paged-acp")?;
    let file = scratch.0.join("chat.jsonl");
    let mut bytes = vec![0xff, b'\n'];
    for i in 0..24 {
        let prompt = krad_domain::ChatEntry::User {
            text: format!("ask-{i}"),
            preset: krad_domain::AgentPreset::ClaudeCode,
            model: None,
            images: Vec::new(),
        };
        serde_json::to_writer(&mut bytes, &prompt)?;
        bytes.push(b'\n');
    }
    fs::write(&file, bytes)?;
    let page = Transcript::Acp(file.clone()).read_in(&scratch.0, &scratch.0)?;
    assert_eq!(page.messages.len(), 48);
    assert!(page.has_more());
    assert!(page.clone().earlier().is_err());
    fs::write(&file, [])?;
    assert!(page.earlier().is_err());
    Ok(())
}
