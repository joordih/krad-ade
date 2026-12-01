use super::*;

const PARENT: &str = r#"{"step_index":0,"type":"USER_INPUT","content":"<USER_REQUEST>\ndelegate it\n</USER_REQUEST>"}
{"step_index":1,"type":"PLANNER_RESPONSE","tool_calls":[{"name":"update_steps","args":{"steps":"[]"}},{"name":"invoke_subagent","args":{"Prompt":"\"List the files.\"","Role":"\"Workspace File Inspector\"","TypeName":"\"self\""}}]}
{"step_index":2,"type":"GENERIC","content":"OK"}
{"step_index":3,"type":"GENERIC","content":"Created At: x\nCreated the following subagent:\n{\n  \"conversationId\":  \"8adcd242-c902\",\n  \"logAbsoluteUri\":  \"file:///C:/brain/8adcd242-c902/transcript.jsonl\"\n}\nThe subagent will send you a message when it has completed its task."}
{"step_index":4,"type":"PLANNER_RESPONSE","tool_calls":[{"name":"invoke_subagent","args":{"Prompt":"\"Read the docs.\"","Role":"\"Reader\""}}]}
{"step_index":5,"type":"GENERIC","content":"Created the following subagent:\n{\"conversationId\": \"9bcde353-d013\"}"}
{"step_index":6,"type":"SYSTEM_MESSAGE","content":"<SYSTEM_MESSAGE>\n[Message] timestamp=t sender=8adcd242-c902 priority=HIGH content=done\n</SYSTEM_MESSAGE>"}
"#;

const SUBAGENT: &str = r#"{"step_index":0,"type":"SYSTEM_MESSAGE","content":"not sent by the user"}
{"step_index":1,"type":"PLANNER_RESPONSE","tool_calls":[{"name":"run_command","args":{"CommandLine":"\"Get-ChildItem\""}}]}
{"step_index":2,"type":"GENERIC","content":"Command exited with code 0."}
{"step_index":3,"type":"PLANNER_RESPONSE","content":"Report sent to caller."}
"#;

fn id(text: &str) -> ResumeId {
    ResumeId::try_from(text.to_owned()).unwrap_or_else(|_| unreachable!("a valid id"))
}

#[test]
fn each_invoked_subagent_is_found_with_its_role_task_and_whether_it_reported() {
    assert_eq!(
        subagents_of(PARENT),
        [
            AntigravitySubagent {
                meta: SubagentMeta {
                    tool_use_id: ToolUseId::from("agy-step-3"),
                    agent_type: Some("Workspace File Inspector".to_owned()),
                    description: Some("List the files.".to_owned()),
                    finished: true,
                },
                conversation: id("8adcd242-c902"),
            },
            AntigravitySubagent {
                meta: SubagentMeta {
                    tool_use_id: ToolUseId::from("agy-step-5"),
                    agent_type: Some("Reader".to_owned()),
                    description: Some("Read the docs.".to_owned()),
                    finished: false,
                },
                conversation: id("9bcde353-d013"),
            },
        ]
    );
}

#[test]
fn a_subagent_transcript_is_read_again_from_the_entries_already_taken() -> io::Result<()> {
    let folder = std::env::temp_dir().join(format!("krad-agy-subagent-{}", std::process::id()));
    std::fs::create_dir_all(&folder)?;
    let record = folder.join("transcript.jsonl");
    std::fs::write(&record, SUBAGENT)?;
    let first = read_antigravity_subagent(&HostLink::Local, &record, 0)?;
    assert_eq!(first.entries.len(), 3);
    assert_eq!(first.next, 3);
    let again = read_antigravity_subagent(&HostLink::Local, &record, first.next)?;
    assert_eq!(again.entries, []);
    std::fs::remove_dir_all(&folder)?;
    Ok(())
}
