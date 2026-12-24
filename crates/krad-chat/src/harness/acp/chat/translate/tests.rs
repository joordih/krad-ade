use agent_client_protocol_schema::v1::SessionId;

use super::*;
use krad_domain::{ChecklistItem, ChecklistStatus, FileEdit};
use serde_json::json;
use std::path::{Path, PathBuf};

fn translator() -> Translator {
    Translator::new(AgentPaths::on_host(PathBuf::from("/w")))
}

fn update(value: serde_json::Value) -> SessionUpdate {
    crate::harness::acp::lenient::read_update(value)
        .unwrap_or_else(|error| unreachable!("a valid update: {error}"))
}

fn tools(events: &[LiveEvent]) -> Vec<&ToolCall> {
    events
        .iter()
        .filter_map(|event| match event {
            LiveEvent::Chat(ChatEvent::Tool(call)) => Some(call),
            _ => None,
        })
        .collect()
}

#[test]
fn a_bare_pending_tool_waits_for_its_details_before_it_shows() {
    let mut translator = translator();
    let pending = translator.translate(update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "c1", "title": "write", "kind": "edit", "status": "pending"
    })));
    assert_eq!(pending, Vec::<LiveEvent>::new());
    let detailed = translator.translate(update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "in_progress",
        "rawInput": {"path": "/w/hello.txt", "content": "hi"}
    })));
    let shown = tools(&detailed);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].summary, "/w/hello.txt");
    assert_eq!(
        translator.translate(update(
            json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed"})
        )),
        Vec::<LiveEvent>::new()
    );
}

#[test]
fn a_thought_ends_with_the_next_update_and_an_undetailed_tool_shows_when_the_turn_ends() {
    let mut translator = translator();
    for piece in ["hm", "m"] {
        let thinking = translator.translate(update(json!({
            "sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": piece}
        })));
        assert_eq!(thinking, Vec::<LiveEvent>::new());
    }
    let called = translator.translate(update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "c2", "title": "think", "kind": "think", "status": "pending"
    })));
    assert_eq!(
        called,
        [LiveEvent::Chat(ChatEvent::Thinking("hmm".to_owned()))]
    );
    let ended = translator.turn_ended();
    assert_eq!(tools(&ended).len(), 1);
    assert_eq!(translator.turn_ended(), Vec::<LiveEvent>::new());
}

#[test]
fn commands_reach_the_catalog() {
    let mut translator = translator();
    let events = translator.translate(update(json!({
        "sessionUpdate": "available_commands_update",
        "availableCommands": [{"name": "review", "description": "review changes"}]
    })));
    assert!(matches!(
        events.as_slice(),
        [LiveEvent::Ready(catalog)] if catalog.commands[0].name == "review"
    ));
}

#[test]
fn every_diff_of_a_tool_call_shows_and_a_later_one_is_placed_as_an_edit() {
    let mut translator = translator();
    let called = translator.translate(update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "c3", "title": "edit", "kind": "edit", "status": "in_progress",
        "content": [
            {"type": "diff", "path": "/w/a.rs", "oldText": "a\n", "newText": "b\n"},
            {"type": "diff", "path": "/w/b.rs", "newText": "c\n"}
        ]
    })));
    let paths: Vec<&str> = tools(&called)
        .iter()
        .flat_map(|call| call.edits.iter().map(|edit| edit.path.as_str()))
        .collect();
    assert_eq!(paths, ["a.rs", "b.rs"]);
    let more = translator.translate(update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "c3",
        "content": [
            {"type": "diff", "path": "/w/a.rs", "oldText": "a\n", "newText": "b\n"},
            {"type": "diff", "path": "/w/b.rs", "newText": "c\n"},
            {"type": "diff", "path": "/w/c.rs", "newText": "d\n"}
        ]
    })));
    assert!(matches!(more.as_slice(),
        [LiveEvent::Chat(ChatEvent::Edited { tool, edit })]
            if tool.as_str() == "c3" && edit.path == "c.rs"));
}

#[test]
fn a_new_title_updates_the_shown_tool_under_its_id() {
    let mut translator = translator();
    let called = translator.translate(update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "c4", "title": "Read", "kind": "read", "status": "in_progress"
    })));
    assert_eq!(tools(&called).len(), 1);
    let retitled = translator.translate(update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "c4", "title": "Read src/main.rs"
    })));
    assert!(matches!(retitled.as_slice(),
        [LiveEvent::Chat(ChatEvent::ToolUpdated(call))]
            if call.name == "Read src/main.rs" && call.id.as_ref().map(ToolUseId::as_str) == Some("c4")));
}

#[test]
fn a_wsl_agent_s_diffs_and_locations_show_as_the_app_sees_them() {
    let runner = crate::transport::process::Runner::Wsl {
        distro: "Ubuntu".to_owned(),
        program: "opencode".to_owned(),
    };
    let mut translator = Translator::new(AgentPaths::of(
        &runner,
        Path::new(r"\\wsl.localhost\Ubuntu\home\dev\api"),
    ));
    let called = translator.translate(update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "w1", "title": "Edit", "kind": "edit",
        "status": "in_progress", "locations": [{"path": "/home/dev/api/src/lib.rs"}],
        "content": [
            {"type": "diff", "path": "/home/dev/api/src/lib.rs", "newText": "a\n"},
            {"type": "diff", "path": "/mnt/c/notes.md", "newText": "b\n"}
        ]
    })));
    let call = tools(&called)[0];
    assert_eq!(call.summary, "src/lib.rs");
    let paths: Vec<&str> = call.edits.iter().map(|edit| edit.path.as_str()).collect();
    assert_eq!(paths, ["src/lib.rs", r"C:\notes.md"]);
}

#[test]
fn a_session_cost_in_dollars_is_its_running_total_and_another_currency_is_left_out() {
    let mut translator = translator();
    let spent = |events: Vec<LiveEvent>| {
        events
            .into_iter()
            .filter_map(|event| match event {
                LiveEvent::Spent(report) => Some(report),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let dollars = translator.translate(update(json!({
        "sessionUpdate": "usage_update", "used": 10, "size": 100,
        "cost": {"amount": 0.75, "currency": "USD"}
    })));
    assert_eq!(
        spent(dollars),
        [UsageReport::RunningTotal(ReportedUsage {
            cost: krad_domain::UsdCost::try_from(0.75).ok(),
            ..ReportedUsage::default()
        })]
    );
    let euros = translator.translate(update(json!({
        "sessionUpdate": "usage_update", "used": 10, "size": 100,
        "cost": {"amount": 0.75, "currency": "EUR"}
    })));
    assert_eq!(spent(euros), []);
}

#[test]
fn a_command_whose_input_has_no_known_key_shows_its_title_and_asks_with_it() {
    let mut translator = translator();
    let called = translator.translate(update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "c9", "title": "echo hola", "kind": "execute",
        "status": "in_progress", "rawInput": {"CommandLine": "echo hola", "WaitMsBeforeAsync": 5000}
    })));
    let shown = tools(&called);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].summary, "echo hola");
    let asked = translator.asked_tool(
        &serde_json::from_value(json!({
            "toolCallId": "c9", "status": "pending", "kind": "execute", "title": "echo hola"
        }))
        .unwrap_or_else(|error| unreachable!("a valid tool call: {error}")),
    );
    assert_eq!(asked.summary, "echo hola");
}

#[test]
fn a_tool_shown_by_its_name_keeps_an_empty_summary() {
    let mut translator = translator();
    let called = translator.translate(update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "c10", "title": "browser", "kind": "other", "status": "in_progress"
    })));
    let shown = tools(&called);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].summary, "");
}

fn tool_output(event: &LiveEvent) -> Option<(String, ToolOutput)> {
    match event {
        LiveEvent::Chat(ChatEvent::ToolOutput { tool, output }) => {
            Some((tool.as_str().to_owned(), output.clone()))
        }
        _ => None,
    }
}

#[test]
fn tool_call_content_text_outputs_once_and_replaces_its_output() {
    let mut translator = translator();
    let called = translator.translate(update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "c20", "title": "run", "kind": "execute",
        "status": "in_progress",
        "content": [{"type": "content", "content": {"type": "text", "text": "one"}}]
    })));
    assert!(
        matches!(&called[0], LiveEvent::Chat(ChatEvent::Tool(call)) if call.id.as_ref().is_some_and(|id| id.as_str() == "c20"))
    );
    let output = called.iter().find_map(tool_output);
    assert_eq!(
        output,
        Some((
            "c20".to_owned(),
            ToolOutput {
                text: "one".to_owned(),
                ..ToolOutput::default()
            }
        ))
    );
    let repeated = translator.translate(update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "c20",
        "content": [{"type": "content", "content": {"type": "text", "text": "one"}}]
    })));
    assert_eq!(repeated, Vec::new());
    let replaced = translator.translate(update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "c20",
        "content": [
            {"type": "content", "content": {"type": "text", "text": "two"}},
            {"type": "content", "content": {"type": "text", "text": "three"}}
        ]
    })));
    assert_eq!(
        replaced.iter().find_map(tool_output),
        Some((
            "c20".to_owned(),
            ToolOutput {
                text: "two\nthree".to_owned(),
                ..ToolOutput::default()
            }
        ))
    );
    let cleared = translator.translate(update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "c20", "content": []
    })));
    assert_eq!(
        cleared.iter().find_map(tool_output),
        Some(("c20".to_owned(), ToolOutput::default()))
    );
    let again = translator.translate(update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "c20", "content": []
    })));
    assert_eq!(again, Vec::new());
}

#[test]
fn tool_content_output_waits_until_the_row_is_shown_and_a_terminal_wins() {
    let mut translator = translator();
    let pending = translator.translate(update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "c21", "title": "write", "kind": "edit",
        "status": "pending",
        "content": [{"type": "content", "content": {"type": "text", "text": "hidden"}}]
    })));
    assert_eq!(pending, Vec::new());
    let shown = translator.translate(update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "c21", "status": "in_progress",
        "locations": [{"path": "/w/a.txt"}]
    })));
    assert!(matches!(&shown[0], LiveEvent::Chat(ChatEvent::Tool(_))));
    assert_eq!(
        shown.iter().find_map(tool_output),
        Some((
            "c21".to_owned(),
            ToolOutput {
                text: "hidden".to_owned(),
                ..ToolOutput::default()
            }
        ))
    );

    let terminal = translator.translate(update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "c22", "title": "run", "kind": "execute",
        "status": "in_progress",
        "content": [
            {"type": "content", "content": {"type": "text", "text": "ignored"}},
            {"type": "terminal", "terminalId": "term_1"}
        ]
    })));
    assert!(terminal.iter().all(|event| tool_output(event).is_none()));
    let changed = translator.translate(update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "c22",
        "content": [
            {"type": "content", "content": {"type": "text", "text": "still ignored"}},
            {"type": "terminal", "terminalId": "term_1"}
        ]
    })));
    assert!(changed.iter().all(|event| tool_output(event).is_none()));
}

#[test]
fn long_tool_content_output_keeps_the_same_tail_limit_in_a_fenced_terminal_way() {
    let limit = crate::harness::acp::chat::output::SHOWN_OUTPUT_BYTES;
    let mut translator = translator();
    let called = translator.translate(update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "c23", "title": "run", "kind": "execute",
        "status": "in_progress",
        "content": [{"type": "content", "content": {
            "type": "text", "text": format!("é{}", "a".repeat(limit - 1))
        }}]
    })));
    let (_, output) = called
        .iter()
        .find_map(tool_output)
        .unwrap_or_else(|| unreachable!("the tool emitted its output"));
    assert!(output.truncated);
    assert_eq!(output.text.len(), limit - 1);
}

#[test]
fn non_text_message_content_becomes_markdown_and_fenced_text() {
    let mut translator = translator();
    let linked = translator.translate(update(json!({
        "sessionUpdate": "agent_message_chunk",
        "content": {
            "type": "resource_link",
            "name": "main.rs",
            "uri": "file:///w/main.rs",
            "title": "src [main].rs \\ tool"
        }
    })));
    assert_eq!(
        linked,
        [LiveEvent::Chat(ChatEvent::TextDelta(
            "[src \\[main\\].rs \\\\ tool](file:///w/main.rs)".to_owned()
        ))]
    );
    let text = "first\n````\ncode\n````\nlast";
    let embedded = translator.translate(update(json!({
        "sessionUpdate": "agent_message_chunk",
        "content": {
            "type": "resource",
            "resource": {"uri": "file:///w/a.md", "text": text}
        }
    })));
    assert_eq!(
        embedded,
        [LiveEvent::Chat(ChatEvent::TextDelta(format!(
            "\n`````\n{text}\n`````\n"
        )))]
    );
    for (block, expected) in [
        (
            json!({"type": "resource", "resource": {"uri": "file:///w/a.png", "blob": "iVBOR", "mimeType": "image/png"}}),
            "[Binary resource (image/png)](file:///w/a.png)".to_owned(),
        ),
        (
            json!({"type": "image", "data": "AA==", "mimeType": "image/png"}),
            "[Image (image/png)]".to_owned(),
        ),
        (
            json!({"type": "image", "data": "AA==", "mimeType": "image/jpeg", "uri": "file:///w/a b.jpg"}),
            "[Image (image/jpeg)](file:///w/a%20b.jpg)".to_owned(),
        ),
        (
            json!({"type": "audio", "data": "AA==", "mimeType": "audio/wav"}),
            "[Audio (audio/wav)]".to_owned(),
        ),
    ] {
        let labeled = translator.translate(update(json!({
            "sessionUpdate": "agent_message_chunk",
            "content": block
        })));
        assert_eq!(labeled, [LiveEvent::Chat(ChatEvent::TextDelta(expected))]);
        assert!(!format!("{labeled:?}").contains("iVBOR"));
        assert!(!format!("{labeled:?}").contains("AA=="));
    }
}

#[test]
fn tool_output_shows_media_labels_and_keeps_resource_links_and_text_resources() {
    let mut translator = translator();
    let called = translator.translate(update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "c-1", "title": "read", "kind": "read",
        "status": "completed",
        "content": [
            {"type": "content", "content": {"type": "text", "text": "plain"}},
            {"type": "content", "content": {
                "type": "resource_link", "name": "a.rs", "uri": "file:///w/a.rs"
            }},
            {"type": "content", "content": {
                "type": "resource", "resource": {"uri": "file:///w/a.md", "text": "embedded"}
            }},
            {"type": "content", "content": {
                "type": "image", "data": "AA==", "mimeType": "image/png"
            }},
            {"type": "content", "content": {
                "type": "audio", "data": "AA==", "mimeType": "audio/wav"
            }},
            {"type": "content", "content": {
                "type": "resource", "resource": {"uri": "file:///w/a.bin", "blob": "AA=="}
            }}
        ]
    })));
    let (_, output) = called
        .iter()
        .find_map(tool_output)
        .unwrap_or_else(|| unreachable!("the tool emitted its output"));
    assert_eq!(
        output.text,
        "plain\n[a.rs](file:///w/a.rs)\n\n```\nembedded\n```\n\n[Image (image/png)]\n[Audio (audio/wav)]\n[Binary resource](file:///w/a.bin)"
    );
    assert!(!output.text.contains("AA=="));
}

#[test]
fn resource_links_encode_characters_that_break_a_markdown_destination() {
    let mut translator = translator();
    let linked = translator.translate(update(json!({
        "sessionUpdate": "agent_message_chunk",
        "content": {
            "type": "resource_link",
            "name": "a b(1)<x>.md",
            "uri": "file:///w/a b(1)<x>.md?q=a\nb"
        }
    })));
    assert_eq!(
        linked,
        [LiveEvent::Chat(ChatEvent::TextDelta(
            "[a b(1)<x>.md](file:///w/a%20b%281%29%3Cx%3E.md?q=a%0Ab)".to_owned()
        ))]
    );
}

#[test]
fn text_chunks_around_a_fenced_resource_keep_the_fence_on_its_own_lines() {
    let mut translator = translator();
    let mut text = String::new();
    for content in [
        json!({"type": "text", "text": "before"}),
        json!({"type": "resource", "resource": {"uri": "file:///w/a.md", "text": "code"}}),
        json!({"type": "text", "text": "after"}),
    ] {
        for event in translator.translate(update(json!({
            "sessionUpdate": "agent_message_chunk",
            "content": content
        }))) {
            if let LiveEvent::Chat(ChatEvent::TextDelta(piece)) = event {
                text.push_str(&piece);
            }
        }
    }
    assert_eq!(text, "before\n```\ncode\n```\nafter");
}

fn outputs(events: &[LiveEvent]) -> Vec<(&str, ToolOutput)> {
    events
        .iter()
        .filter_map(|event| match event {
            LiveEvent::Chat(ChatEvent::ToolOutput { tool, output }) => {
                Some((tool.as_str(), output.clone()))
            }
            _ => None,
        })
        .collect()
}

fn updated(events: &[LiveEvent]) -> Vec<&ToolCall> {
    events
        .iter()
        .filter_map(|event| match event {
            LiveEvent::Chat(ChatEvent::ToolUpdated(call)) => Some(call),
            _ => None,
        })
        .collect()
}

fn checklist(events: &[LiveEvent]) -> Vec<&Checklist> {
    events
        .iter()
        .filter_map(|event| match event {
            LiveEvent::Chat(ChatEvent::Checklist(list)) => Some(list),
            _ => None,
        })
        .collect()
}

#[test]
fn a_notice_becomes_a_row_with_its_severity_and_description() {
    let mut translator = translator();
    let warned = translator.translate(update(json!({
        "sessionUpdate": "notice", "severity": "warning",
        "title": "MCP server unavailable", "description": "Continuing without it."
    })));
    let shown = tools(&warned);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].name, "MCP server unavailable");
    assert_eq!(shown[0].summary, "Warning");
    assert_eq!(shown[0].kind, krad_domain::ToolKind::Other);
    assert_eq!(
        outputs(&warned),
        [(
            shown[0].id.as_ref().map_or_default(ToolUseId::as_str),
            ToolOutput {
                text: "Continuing without it.".to_owned(),
                ..ToolOutput::default()
            }
        )]
    );
    let info = translator.translate(update(json!({
        "sessionUpdate": "notice", "severity": "info", "title": "Heads up"
    })));
    assert_eq!(tools(&info)[0].summary, "");
    assert_eq!(outputs(&info).len(), 0);
    let failed = translator.translate(update(json!({
        "sessionUpdate": "notice", "severity": "error", "title": "Broke"
    })));
    assert_eq!(tools(&failed)[0].summary, "Error");
}

#[test]
fn compaction_creates_a_row_on_its_first_notice_and_patches_it_in_place() {
    let mut translator = translator();
    let chunked = translator.translate(update(json!({
        "sessionUpdate": "compaction_summary_chunk", "compactionId": "c1",
        "content": {"type": "text", "text": "Kept "}
    })));
    let row = tools(&chunked);
    assert_eq!(row.len(), 1);
    assert_eq!(row[0].name, "Compacting context");
    assert_eq!(outputs(&chunked)[0].1.text, "Kept ");
    let more = translator.translate(update(json!({
        "sessionUpdate": "compaction_summary_chunk", "compactionId": "c1",
        "content": {"type": "text", "text": "context"}
    })));
    assert_eq!(tools(&more).len(), 0);
    assert_eq!(outputs(&more)[0].1.text, "Kept context");
    let done = translator.translate(update(json!({
        "sessionUpdate": "compaction_update", "compactionId": "c1", "status": "completed",
        "summary": [{"type": "text", "text": "Replaced"}]
    })));
    assert_eq!(updated(&done)[0].name, "Context compacted");
    assert_eq!(outputs(&done)[0].1.text, "Replaced");
    let failed = translator.translate(update(json!({
        "sessionUpdate": "compaction_update", "compactionId": "c1", "status": "failed",
        "error": "too big"
    })));
    assert_eq!(updated(&failed)[0].name, "Context compaction failed");
    assert_eq!(outputs(&failed)[0].1.text, "Replaced\ntoo big");
    let cleared = translator.translate(update(json!({
        "sessionUpdate": "compaction_update", "compactionId": "c1", "status": "cancelled",
        "summary": null, "error": null
    })));
    assert_eq!(updated(&cleared)[0].name, "Context compaction cancelled");
    assert_eq!(outputs(&cleared)[0].1.text, "");
    let unknown = translator.translate(update(json!({
        "sessionUpdate": "compaction_update", "compactionId": "c2", "status": "future"
    })));
    assert_eq!(tools(&unknown)[0].name, "Context compaction");
    let emptied = translator.translate(update(json!({
        "sessionUpdate": "compaction_update", "compactionId": "c2", "status": "future",
        "summary": []
    })));
    assert_eq!(tools(&emptied).len(), 0);
}

#[test]
fn item_plans_concatenate_and_markdown_plans_become_plan_rows() {
    let mut translator = translator();
    let first = translator.translate(update(json!({
        "sessionUpdate": "plan_update",
        "plan": {"type": "items", "planId": "p1", "entries": [
            {"content": "One", "priority": "high", "status": "pending"}
        ]}
    })));
    assert_eq!(
        checklist(&first)[0].items,
        [ChecklistItem {
            text: "One".to_owned(),
            status: ChecklistStatus::Pending
        }]
    );
    let second = translator.translate(update(json!({
        "sessionUpdate": "plan_update",
        "plan": {"type": "items", "planId": "p2", "entries": [
            {"content": "Two", "priority": "low", "status": "in_progress"}
        ]}
    })));
    let texts: Vec<&str> = checklist(&second)[0]
        .items
        .iter()
        .map(|item| item.text.as_str())
        .collect();
    assert_eq!(texts, ["One", "Two"]);
    let replaced = translator.translate(update(json!({
        "sessionUpdate": "plan_update",
        "plan": {"type": "items", "planId": "p1", "entries": [
            {"content": "Uno", "priority": "high", "status": "completed"}
        ]}
    })));
    let texts: Vec<&str> = checklist(&replaced)[0]
        .items
        .iter()
        .map(|item| item.text.as_str())
        .collect();
    assert_eq!(texts, ["Uno", "Two"]);
    let markdown = translator.translate(update(json!({
        "sessionUpdate": "plan_update",
        "plan": {"type": "markdown", "planId": "p3", "content": "# Plan",
            "path": "/w/PLAN.md"}
    })));
    let row = tools(&markdown);
    assert_eq!(row[0].name, "Plan");
    assert_eq!(row[0].kind, krad_domain::ToolKind::Plan);
    assert_eq!(row[0].summary, "PLAN.md");
    assert_eq!(outputs(&markdown)[0].1.text, "# Plan");
    let changed = translator.translate(update(json!({
        "sessionUpdate": "plan_update",
        "plan": {"type": "markdown", "planId": "p3", "content": "# New"}
    })));
    assert_eq!(updated(&changed)[0].summary, "");
    assert_eq!(outputs(&changed)[0].1.text, "# New");
    let removed = translator.translate(update(json!({
        "sessionUpdate": "plan_removed", "planId": "p3"
    })));
    assert_eq!(updated(&removed)[0].name, "Plan removed");
    assert_eq!(outputs(&removed)[0].1.text, "");
    let ignored = translator.translate(update(json!({
        "sessionUpdate": "plan_removed", "planId": "unknown"
    })));
    assert_eq!(ignored.len(), 0);
    let dropped = translator.translate(update(json!({
        "sessionUpdate": "plan_removed", "planId": "p2"
    })));
    let texts: Vec<&str> = checklist(&dropped)[0]
        .items
        .iter()
        .map(|item| item.text.as_str())
        .collect();
    assert_eq!(texts, ["Uno"]);
    let emptied = translator.translate(update(json!({
        "sessionUpdate": "plan_removed", "planId": "p1"
    })));
    assert_eq!(checklist(&emptied)[0].items.len(), 0);
    let typed = translator.translate(update(json!({
        "sessionUpdate": "plan_update",
        "plan": {"type": "items", "planId": "p4", "entries": [
            {"content": "Step", "priority": "high", "status": "pending"}
        ]}
    })));
    assert_eq!(checklist(&typed)[0].items.len(), 1);
    let switched = translator.translate(update(json!({
        "sessionUpdate": "plan_update",
        "plan": {"type": "markdown", "planId": "p4", "content": "Doc"}
    })));
    assert_eq!(checklist(&switched)[0].items.len(), 0);
    assert_eq!(tools(&switched)[0].name, "Plan");
}

#[test]
fn session_messages_become_rows_named_by_their_other_session() {
    let mut translator = translator();
    translator.session_opened(SessionId::new("root"), false);
    translator.session_titled(
        &SessionId::new("child"),
        Some("Test investigator".to_owned()),
    );
    let outgoing = translator.translate(update(json!({
        "sessionUpdate": "session_message", "messageId": "m1",
        "senderSessionId": "root", "recipientSessionId": "child",
        "content": [{"type": "text", "text": "Find out"}]
    })));
    assert_eq!(tools(&outgoing)[0].name, "Message to Test investigator");
    assert_eq!(outputs(&outgoing)[0].1.text, "Find out");
    let chunk = translator.translate(update(json!({
        "sessionUpdate": "session_message_chunk", "messageId": "m1",
        "content": {"type": "text", "text": " why"}
    })));
    assert_eq!(tools(&chunk).len(), 0);
    assert_eq!(outputs(&chunk)[0].1.text, "Find out why");
    let incoming = translator.translate(update(json!({
        "sessionUpdate": "session_message", "messageId": "m2",
        "senderSessionId": "child", "recipientSessionId": "root",
        "content": [{"type": "text", "text": "Done"}]
    })));
    assert_eq!(tools(&incoming)[0].name, "Message from Test investigator");
    let unknown = translator.translate(update(json!({
        "sessionUpdate": "session_message", "messageId": "m3",
        "recipientSessionId": "root",
        "content": [{"type": "text", "text": "Hello"}]
    })));
    assert_eq!(tools(&unknown)[0].name, "Message from another session");
    let later = translator.translate(update(json!({
        "sessionUpdate": "session_message", "messageId": "m3", "senderSessionId": "child"
    })));
    assert_eq!(updated(&later)[0].name, "Message from Test investigator");
    let cleared = translator.translate(update(json!({
        "sessionUpdate": "session_message", "messageId": "m3", "content": null
    })));
    assert_eq!(outputs(&cleared)[0].1.text, "");
}

#[test]
fn a_session_reference_in_a_tool_call_adds_the_child_title_to_its_output() {
    let mut translator = translator();
    translator.session_titled(
        &SessionId::new("child"),
        Some("Test investigator".to_owned()),
    );
    let called = translator.translate(update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "c1", "title": "wait",
        "kind": "other", "status": "in_progress",
        "content": [
            {"type": "content", "content": {"type": "text", "text": "waiting"}},
            {"type": "session", "sessionId": "child"}
        ]
    })));
    assert_eq!(outputs(&called)[0].1.text, "waiting\nTest investigator");
    let unknown = translator.translate(update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "c2", "title": "wait",
        "kind": "other", "status": "in_progress",
        "content": [{"type": "session", "sessionId": "other"}]
    })));
    assert_eq!(outputs(&unknown)[0].1.text, "other");
}

#[test]
fn a_subagent_row_and_its_output_survive_the_end_of_a_turn() {
    let mut translator = translator();
    let child = SessionId::new("child");
    let row = translator.subagent_row(&child, "Worker", "Runs tests · Running");
    assert_eq!(tools(&row)[0].name, "Worker");
    assert_eq!(tools(&row)[0].kind, krad_domain::ToolKind::Subagent);
    assert_eq!(tools(&row)[0].summary, "Runs tests · Running");
    assert_eq!(translator.turn_ended(), Vec::new());
    let patched = translator.subagent_row(&child, "Worker", "Runs tests · Finished");
    assert_eq!(updated(&patched)[0].summary, "Runs tests · Finished");
    let output = translator.child_output(
        &child,
        ToolOutput {
            text: "hello".to_owned(),
            ..ToolOutput::default()
        },
    );
    assert_eq!(outputs(&output)[0].1.text, "hello");
}

#[test]
fn agent_tools_named_like_synthetic_rows_are_escaped_consistently() {
    let mut translator = translator();
    let plan = translator.translate(update(json!({
        "sessionUpdate": "plan_update",
        "plan": {"type": "markdown", "planId": "1", "content": "Doc"}
    })));
    let synthetic = tools(&plan)[0]
        .id
        .clone()
        .unwrap_or_else(|| unreachable!("a plan row has an id"));
    let named = synthetic.as_str().to_owned();
    let called = translator.translate(update(json!({
        "sessionUpdate": "tool_call", "toolCallId": named, "title": "run",
        "kind": "execute", "status": "in_progress",
        "content": [
            {"type": "content", "content": {"type": "text", "text": "out"}},
            {"type": "terminal", "terminalId": "term-1"}
        ]
    })));
    let tool = tools(&called)[0];
    let escaped = tool
        .id
        .clone()
        .unwrap_or_else(|| unreachable!("a tool has an id"));
    assert_ne!(escaped, synthetic);
    assert!(escaped.as_str().starts_with("krad-acp-agent-"));
    let terminals = translator.take_terminals();
    assert_eq!(terminals[0].0, escaped);
    let ordinary = translator.translate(update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "run",
        "kind": "execute", "status": "completed"
    })));
    assert_eq!(
        tools(&ordinary)[0].id.as_ref().map(ToolUseId::as_str),
        Some("t1")
    );
    let output = translator.translate(update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": named, "status": "completed"
    })));
    assert_eq!(outputs(&output).len(), 0);
    let edited = translator.translate(update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": named,
        "content": [
            {"type": "diff", "path": "/w/a.rs", "newText": "x\n"},
            {"type": "terminal", "terminalId": "term-1"}
        ]
    })));
    assert!(edited.iter().any(|event| matches!(
        event,
        LiveEvent::Chat(ChatEvent::Edited { tool, .. }) if tool == &escaped
    )));
    let written = translator.written(FileEdit {
        path: "a.rs".to_owned(),
        lines: Vec::new(),
    });
    let standalone = tools(&written)[0]
        .id
        .clone()
        .unwrap_or_else(|| unreachable!("a write has an id"));
    assert_ne!(standalone, escaped);
    assert_ne!(standalone, synthetic);
    assert!(standalone.as_str().starts_with("krad-acp-"));
}

#[test]
fn a_new_session_resets_the_row_caches_and_scopes_its_ids() {
    let mut translator = translator();
    let first = SessionId::new("s1");
    let second = SessionId::new("s2");
    translator.session_opened(first.clone(), false);
    let plan = translator.translate(update(json!({
        "sessionUpdate": "plan_update",
        "plan": {"type": "markdown", "planId": "p", "content": "First"}
    })));
    let old_plan = tools(&plan)[0]
        .id
        .clone()
        .unwrap_or_else(|| unreachable!("a plan row has an id"));
    let compacted = translator.translate(update(json!({
        "sessionUpdate": "compaction_summary_chunk", "compactionId": "c",
        "content": {"type": "text", "text": "First"}
    })));
    let old_compaction = tools(&compacted)[0]
        .id
        .clone()
        .unwrap_or_else(|| unreachable!("a compaction row has an id"));
    let message = translator.translate(update(json!({
        "sessionUpdate": "session_message", "messageId": "m",
        "senderSessionId": "s1", "recipientSessionId": "s2",
        "content": [{"type": "text", "text": "First"}]
    })));
    let old_message = tools(&message)[0]
        .id
        .clone()
        .unwrap_or_else(|| unreachable!("a message row has an id"));
    translator.session_opened(second, false);
    let plan = translator.translate(update(json!({
        "sessionUpdate": "plan_update",
        "plan": {"type": "markdown", "planId": "p", "content": "Second"}
    })));
    let new_plan = tools(&plan)[0]
        .id
        .clone()
        .unwrap_or_else(|| unreachable!("a plan row has an id"));
    assert_eq!(tools(&plan).len(), 1);
    assert_ne!(new_plan, old_plan);
    let compacted = translator.translate(update(json!({
        "sessionUpdate": "compaction_summary_chunk", "compactionId": "c",
        "content": {"type": "text", "text": "Second"}
    })));
    assert_eq!(tools(&compacted).len(), 1);
    assert_ne!(tools(&compacted)[0].id.as_ref(), Some(&old_compaction));
    let message = translator.translate(update(json!({
        "sessionUpdate": "session_message", "messageId": "m",
        "senderSessionId": "s1", "recipientSessionId": "s2",
        "content": [{"type": "text", "text": "Second"}]
    })));
    assert_eq!(tools(&message).len(), 1);
    assert_ne!(tools(&message)[0].id.as_ref(), Some(&old_message));
    assert_eq!(outputs(&message)[0].1.text, "Second");
}
#[test]
fn scoped_row_ids_stay_distinct_when_session_and_key_share_a_separator() {
    let mut translator = translator();
    translator.session_opened(SessionId::new("a-b"), false);
    let first = translator.translate(update(json!({
        "sessionUpdate": "plan_update",
        "plan": {"type": "markdown", "planId": "c", "content": "One"}
    })));
    let first_id = tools(&first)[0]
        .id
        .clone()
        .unwrap_or_else(|| unreachable!("a plan row has an id"));
    translator.session_opened(SessionId::new("a"), false);
    let second = translator.translate(update(json!({
        "sessionUpdate": "plan_update",
        "plan": {"type": "markdown", "planId": "b-c", "content": "Two"}
    })));
    let second_id = tools(&second)[0]
        .id
        .clone()
        .unwrap_or_else(|| unreachable!("a plan row has an id"));
    assert_ne!(first_id, second_id);
}

#[test]
fn a_reopened_row_clears_its_persisted_output_only_on_an_explicit_clear() {
    let mut translator = translator();
    translator.session_opened(SessionId::new("root"), true);
    let absent = translator.translate(update(json!({
        "sessionUpdate": "session_message", "messageId": "m1",
        "senderSessionId": "root", "recipientSessionId": "other"
    })));
    assert_eq!(updated(&absent).len(), 1);
    assert_eq!(outputs(&absent), []);
    let cleared = translator.translate(update(json!({
        "sessionUpdate": "session_message", "messageId": "m2", "content": null
    })));
    assert_eq!(updated(&cleared).len(), 1);
    assert_eq!(
        outputs(&cleared)
            .into_iter()
            .map(|(_, output)| output.text)
            .collect::<Vec<_>>(),
        [String::new()]
    );
    let compaction = translator.translate(update(json!({
        "sessionUpdate": "compaction_update", "compactionId": "c1", "status": "cancelled",
        "summary": null, "error": null
    })));
    assert_eq!(updated(&compaction).len(), 1);
    assert_eq!(outputs(&compaction).len(), 1);
    assert_eq!(outputs(&compaction)[0].1.text, "");
}

#[test]
fn a_compaction_keeps_its_truncation_and_bounds_a_long_error() {
    let limit = crate::harness::acp::chat::output::SHOWN_OUTPUT_BYTES;
    let mut translator = translator();
    let long_summary = "s".repeat(limit + 32);
    let truncated = translator.translate(update(json!({
        "sessionUpdate": "compaction_summary_chunk", "compactionId": "c1",
        "content": {"type": "text", "text": long_summary}
    })));
    let (_, output) = outputs(&truncated)
        .into_iter()
        .next()
        .unwrap_or_else(|| unreachable!("the compaction row has output"));
    assert!(output.truncated);
    assert!(output.text.len() <= limit);
    let long_error = "e".repeat(limit * 2);
    let failed = translator.translate(update(json!({
        "sessionUpdate": "compaction_update", "compactionId": "c2", "status": "failed",
        "error": long_error
    })));
    let (_, output) = outputs(&failed)
        .into_iter()
        .next()
        .unwrap_or_else(|| unreachable!("the failed compaction has output"));
    assert!(output.truncated);
    assert!(output.text.len() <= limit);
    assert!(output.text.ends_with('e'));
}
