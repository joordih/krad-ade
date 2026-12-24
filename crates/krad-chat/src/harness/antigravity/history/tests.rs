use super::*;
use krad_domain::ToolKind;

const TRANSCRIPT: &str = r#"{"step_index":0,"source":"USER_EXPLICIT","type":"USER_INPUT","status":"DONE","content":"<USER_REQUEST>\n<krad-ade-instructions>\nYou lead this Krad ADE session.\n</krad-ade-instructions>\n\nlanza un worker que cree hola.txt\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nThe current local time is: 2026-11-28T12:33:09+01:00.\n</ADDITIONAL_METADATA>"}
{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","status":"DONE","model":"gemini-4-hydrogen-low","input_tokens":3097,"cache_read_tokens":9996,"output_tokens":159,"tool_calls":[{"name":"run_command","args":{"CommandLine":"\"krad-ade-agents spawn --agent claude \\\"Crea hola.txt\\\"\"","WaitMsBeforeAsync":"10000"}}]}
{"step_index":2,"source":"MODEL","type":"GENERIC","status":"DONE","content":"Created At: x\nCommand exited with code 1.\n\nCommand output:\nagent bus I/O failure"}
{"step_index":3,"source":"MODEL","type":"PLANNER_RESPONSE","status":"DONE","model":"gemini-4-hydrogen-low","input_tokens":2330,"cache_read_tokens":11044,"tool_calls":[{"name":"run_command","args":{"BypassSandbox":"true","CommandLine":"\"krad-ade-agents spawn --agent claude \\\"Crea hola.txt\\\"\""}}]}
{"step_index":4,"source":"MODEL","type":"GENERIC","status":"ERROR","error":"permission check failed","content":"Encountered error in step execution"}
{"step_index":5,"source":"SYSTEM","type":"SYSTEM_MESSAGE","status":"DONE","content":"not sent by the user"}
{"step_index":6,"source":"MODEL","type":"PLANNER_RESPONSE","status":"DONE","model":"gemini-4-hydrogen-low","content":"No puedo lanzar el worker."}
not a step
{"step_index":7,"source":"USER_EXPLICIT","type":"USER_INPUT","status":"DONE","content":"<USER_REQUEST>\ngracias\n</USER_REQUEST>"}
"#;

fn spawn_call(step: &str) -> ChatEntry {
    ChatEntry::Event(ChatEvent::Tool(ToolCall {
        id: Some(ToolUseId::from(step)),
        name: "run_command".to_owned(),
        kind: ToolKind::Shell,
        summary: r#"krad-ade-agents spawn --agent claude "Crea hola.txt""#.to_owned(),
        edits: Vec::new(),
    }))
}

fn output(step: &str, text: &str, exit_code: Option<u32>) -> ChatEntry {
    ChatEntry::Event(ChatEvent::ToolOutput {
        tool: ToolUseId::from(step),
        output: ToolOutput {
            text: text.to_owned(),
            truncated: false,
            exit_code,
            signal: None,
        },
    })
}

fn user(text: &str) -> ChatEntry {
    ChatEntry::User {
        text: text.to_owned(),
        preset: AgentPreset::Antigravity,
        model: None,
        images: Vec::new(),
    }
}

#[test]
fn agy_s_transcript_reads_as_the_chat_without_the_app_instructions() {
    assert_eq!(
        transcript_entries(TRANSCRIPT),
        [
            user("lanza un worker que cree hola.txt"),
            ChatEntry::Event(ChatEvent::Model("gemini-4-hydrogen-low".to_owned())),
            spawn_call("agy-step-2"),
            ChatEntry::Event(ChatEvent::ContextTokens(13_093)),
            output(
                "agy-step-2",
                "Created At: x\nCommand exited with code 1.\n\nCommand output:\nagent bus I/O failure",
                Some(1)
            ),
            spawn_call("agy-step-4"),
            ChatEntry::Event(ChatEvent::ContextTokens(13_374)),
            output("agy-step-4", "permission check failed", None),
            ChatEntry::Event(ChatEvent::Text("No puedo lanzar el worker.".to_owned())),
            user("gracias"),
        ]
    );
}

#[test]
fn the_transcript_lives_in_agy_s_brain_folder_for_the_conversation() {
    let Ok(id) = ResumeId::try_from("9f92b948".to_owned()) else {
        unreachable!("a valid resume id");
    };
    assert_eq!(
        antigravity_transcript_file(Path::new("/home/u"), &id),
        Path::new("/home/u")
            .join(".gemini")
            .join("antigravity-cli")
            .join("brain")
            .join("9f92b948")
            .join(".system_generated")
            .join("logs")
            .join("transcript.jsonl")
    );
}

#[test]
fn the_last_step_of_the_transcript_tells_whether_agy_works_or_waits() {
    assert_eq!(turn_state(TRANSCRIPT), Some(AgentState::Working));
    let answered = r#"{"step_index":0,"type":"USER_INPUT","content":"hi"}
{"step_index":1,"type":"PLANNER_RESPONSE","tool_calls":[{"name":"run_command","args":{}}]}
{"step_index":2,"type":"GENERIC","content":"ok"}
{"step_index":3,"type":"PLANNER_RESPONSE","content":"done"}
{"step_index":4,"type":"SYSTEM_MESSAGE","content":"not sent by the user"}
"#;
    assert_eq!(turn_state(answered), Some(AgentState::WaitingForInput));
    let running = r#"{"step_index":0,"type":"USER_INPUT","content":"hi"}
{"step_index":1,"type":"PLANNER_RESPONSE","tool_calls":[{"name":"run_command","args":{}}]}
"#;
    assert_eq!(turn_state(running), Some(AgentState::Working));
    assert_eq!(turn_state(""), None);
}
