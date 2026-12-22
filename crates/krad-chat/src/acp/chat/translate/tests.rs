use super::*;
use serde_json::json;
use std::path::{Path, PathBuf};

fn translator() -> Translator {
    Translator::new(AgentPaths::on_host(PathBuf::from("/w")))
}

fn update(value: serde_json::Value) -> SessionUpdate {
    serde_json::from_value(value).unwrap_or_else(|error| unreachable!("a valid update: {error}"))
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
    let runner = crate::process::Runner::Wsl {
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
    let limit = crate::acp::chat::output::SHOWN_OUTPUT_BYTES;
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
    for block in [
        json!({"type": "resource", "resource": {"uri": "file:///w/a.png", "blob": "iVBOR", "mimeType": "image/png"}}),
        json!({"type": "image", "data": "AA==", "mimeType": "image/png"}),
        json!({"type": "audio", "data": "AA==", "mimeType": "audio/wav"}),
    ] {
        let ignored = translator.translate(update(json!({
            "sessionUpdate": "agent_message_chunk",
            "content": block
        })));
        assert_eq!(ignored, Vec::new());
    }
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
