use super::*;

const CONVERSATION: &str = "055e939b-f953-466a-8ee2-86bea2a67ad3";

fn translated(translator: &mut Translator, lines: &[&str]) -> Vec<LiveEvent> {
    lines
        .iter()
        .flat_map(|line| {
            let parsed: Line =
                serde_json::from_str(line).unwrap_or_else(|error| unreachable!("{line}: {error}"));
            translator.translate(parsed)
        })
        .collect()
}

fn chat(events: Vec<LiveEvent>) -> Vec<ChatEvent> {
    events
        .into_iter()
        .filter_map(|event| match event {
            LiveEvent::Chat(event) => Some(event),
            _ => None,
        })
        .collect()
}

#[test]
fn a_turn_reports_its_conversation_text_tool_and_end() {
    let mut translator = Translator::new(None);
    let events = chat(translated(
        &mut translator,
        &[
            r#"{"event":"init","conversation_id":"055e939b-f953-466a-8ee2-86bea2a67ad3","init":{"model":"gemini-3.8-flash-low","cwd":"C:\\ws","tools":["view_file"]}}"#,
            r#"{"event":"step_update","step_update":{"conversation_id":"055e939b-f953-466a-8ee2-86bea2a67ad3","step_index":0,"state":"DONE","step_type":"user_input"}}"#,
            r#"{"event":"step_update","step_update":{"conversation_id":"055e939b-f953-466a-8ee2-86bea2a67ad3","step_index":2,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{"Path":"C:/ws/a.txt"}}}}"#,
            r#"{"event":"step_update","step_update":{"conversation_id":"055e939b-f953-466a-8ee2-86bea2a67ad3","step_index":2,"state":"DONE","step_type":"tool","tool_name":"read_file","duration_seconds":0.13,"tool_info":{"name":"read_file","parameters":{"Path":"C:/ws/a.txt"},"output":"1 lines, 5 bytes"}}}"#,
            r#"{"event":"step_update","step_update":{"conversation_id":"055e939b-f953-466a-8ee2-86bea2a67ad3","step_index":3,"state":"ACTIVE","step_type":"agent_response","text_delta":"hola"}}"#,
            r#"{"event":"step_update","step_update":{"conversation_id":"055e939b-f953-466a-8ee2-86bea2a67ad3","step_index":3,"state":"DONE","step_type":"agent_response","text_delta":"\n","usage":{"input_tokens":2167,"output_tokens":1,"thinking_tokens":0,"cache_read_tokens":9112,"total_tokens":2168}}}"#,
            r#"{"event":"result","result":{"conversation_id":"055e939b-f953-466a-8ee2-86bea2a67ad3","status":"SUCCESS","response":"hola\n","num_turns":1}}"#,
        ],
    ));
    let id = ToolUseId::from("agy-step-2");
    assert_eq!(
        events,
        [
            ChatEvent::Session(
                ResumeId::try_from(CONVERSATION.to_owned())
                    .unwrap_or_else(|_| unreachable!("a uuid is a resume id"))
            ),
            ChatEvent::Model("gemini-3.8-flash-low".to_owned()),
            ChatEvent::Tool(ToolCall {
                id: Some(id.clone()),
                name: "read_file".to_owned(),
                kind: ToolKind::Read,
                summary: "C:/ws/a.txt".to_owned(),
                edits: Vec::new(),
            }),
            ChatEvent::ToolOutput {
                tool: id,
                output: ToolOutput {
                    text: "1 lines, 5 bytes".to_owned(),
                    truncated: false,
                    exit_code: None,
                    signal: None,
                },
            },
            ChatEvent::TextDelta("hola".to_owned()),
            ChatEvent::TextDelta("\n".to_owned()),
            ChatEvent::ContextTokens(11_279),
            ChatEvent::Done,
        ]
    );
    assert_eq!(translator.conversation(), Some(CONVERSATION));
}

#[test]
fn a_resumed_conversation_is_not_reported_again() {
    let mut translator = Translator::new(Some(CONVERSATION.to_owned()));
    let events = chat(translated(
        &mut translator,
        &[
            r#"{"event":"init","conversation_id":"055e939b-f953-466a-8ee2-86bea2a67ad3","init":{"cwd":"/w"}}"#,
        ],
    ));
    assert_eq!(events, []);
}

#[test]
fn a_failed_tool_shows_its_error_and_a_failed_turn_ends_in_an_error() {
    let mut translator = Translator::new(None);
    let events = chat(translated(
        &mut translator,
        &[
            r#"{"event":"step_update","step_update":{"step_index":4,"state":"DONE","step_type":"tool","tool_info":{"name":"run_command","parameters":{"CommandLine":"git status"},"error":{"type":"denied","message":"permission denied"}}}}"#,
            r#"{"event":"result","result":{"status":"ERROR","error":"quota exhausted"}}"#,
            r#"{"event":"result","result":{"status":"INVALID"}}"#,
            r#"{"event":"result","result":{"status":"INTERRUPTED"}}"#,
            r#"{"event":"something_new","something_new":{}}"#,
        ],
    ));
    let id = ToolUseId::from("agy-step-4");
    assert_eq!(
        events,
        [
            ChatEvent::Tool(ToolCall {
                id: Some(id.clone()),
                name: "run_command".to_owned(),
                kind: ToolKind::Shell,
                summary: "git status".to_owned(),
                edits: Vec::new(),
            }),
            ChatEvent::ToolOutput {
                tool: id,
                output: ToolOutput {
                    text: "permission denied".to_owned(),
                    truncated: false,
                    exit_code: None,
                    signal: None,
                },
            },
            ChatEvent::Error("quota exhausted".to_owned()),
            ChatEvent::Error(UNKNOWN_FAILURE.to_owned()),
            ChatEvent::Done,
        ]
    );
}

#[test]
fn a_command_reports_the_exit_code_agy_prints() {
    assert_eq!(
        exit_code(
            "Created At: x
Command exited with code 1.

Command output:
failed"
        ),
        Some(1)
    );
    assert_eq!(exit_code("Command exited with code 0."), Some(0));
    assert_eq!(exit_code("1 lines, 5 bytes"), None);
}

#[test]
fn a_subagent_shows_as_one_subagent_call_and_planned_steps_as_the_checklist() {
    let mut translator = Translator::new(None);
    let events = chat(translated(
        &mut translator,
        &[
            r#"{"event":"step_update","step_update":{"step_index":2,"state":"ACTIVE","step_type":"tool","tool_name":"update_steps","tool_info":{"name":"update_steps","parameters":{"steps":[{"status":"in_progress","title":"Delegate"},{"status":"pending","title":"Report"}]}}}}"#,
            r#"{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","step_type":"subagent","tool_name":"invoke_subagent","subagent_info":{"subagents":[{"type_name":"self","role":"Workspace File Inspector","initial_prompt":"List the files."}]}}}"#,
            r#"{"event":"step_update","step_update":{"step_index":3,"state":"DONE","step_type":"subagent","tool_name":"invoke_subagent","subagent_info":{"subagents":[{"role":"Workspace File Inspector","conversation_id":"8adcd242"}]}}}"#,
        ],
    ));
    assert_eq!(
        events,
        [
            ChatEvent::Tool(ToolCall {
                id: Some(ToolUseId::from("agy-step-2")),
                name: "update_steps".to_owned(),
                kind: ToolKind::Checklist,
                summary: String::new(),
                edits: Vec::new(),
            }),
            ChatEvent::Checklist(Checklist {
                items: vec![
                    ChecklistItem {
                        text: "Delegate".to_owned(),
                        status: ChecklistStatus::InProgress,
                    },
                    ChecklistItem {
                        text: "Report".to_owned(),
                        status: ChecklistStatus::Pending,
                    },
                ],
            }),
            ChatEvent::Tool(ToolCall {
                id: Some(ToolUseId::from("agy-step-3")),
                name: "invoke_subagent".to_owned(),
                kind: ToolKind::Subagent,
                summary: "Workspace File Inspector".to_owned(),
                edits: Vec::new(),
            }),
        ]
    );
}
