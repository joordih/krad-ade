use super::*;
use agent_client_protocol_schema::v1::{
    self, CompactionId, CompactionStatus, CompactionUpdate, ContentBlock, Error, IdleStopReason,
    MessageId, NoticeSeverity, PlanEntryPriority, PlanEntryStatus, SessionId, SessionUpdate,
    StateUpdate, SubagentSessionCapabilities, SubagentUpdate, ToolCallContent, ToolCallStatus,
    ToolKind,
};
use agent_client_protocol_schema::MaybeUndefined;
use serde_json::json;

fn update(value: Value) -> SessionUpdate {
    read_update(value).unwrap_or_else(|error| unreachable!("a valid update: {error}"))
}

#[test]
fn a_tool_call_keeps_its_readable_content_and_an_unknown_kind_reads_as_other() {
    let update = update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "call_001",
        "title": "Editing config",
        "kind": "teleport",
        "status": "in_progress",
        "content": [
            {"type": "diff", "path": "/home/user/project/src/config.json", "oldText": "{}", "newText": "{\"debug\": true}"},
            {"type": "hologram", "data": 1},
            {"type": "terminal", "terminalId": "term_xyz789"},
            {"type": "session", "sessionId": "sess_child_1"}
        ],
        "locations": [{"path": "/home/user/project/src/config.json", "line": 3}],
        "futureField": {"nested": true}
    }));
    let SessionUpdate::ToolCall(call) = update else {
        unreachable!("the tool call reads");
    };
    assert_eq!(call.kind, ToolKind::Other);
    assert_eq!(call.status, ToolCallStatus::InProgress);
    assert_eq!(call.content.len(), 3);
    assert!(matches!(
        &call.content[1],
        ToolCallContent::Terminal(terminal) if terminal.terminal_id.0.as_ref() == "term_xyz789"
    ));
    assert!(matches!(
        &call.content[2],
        ToolCallContent::Session(reference) if reference.session_id.0.as_ref() == "sess_child_1"
    ));
    assert_eq!(call.locations[0].line, Some(3));
}

#[test]
fn usage_reads_and_an_unknown_update_is_skipped() {
    let usage = update(json!({
        "sessionUpdate": "usage_update", "used": 9761, "size": 200_000,
        "cost": {"amount": 0, "currency": "USD"}
    }));
    let SessionUpdate::UsageUpdate(usage) = usage else {
        unreachable!("a usage update reads");
    };
    assert_eq!(usage.used, 9761);
    assert_eq!(usage.size, 200_000);
    let cost = usage
        .cost
        .as_ref()
        .unwrap_or_else(|| unreachable!("the cost reads"));
    assert_eq!(cost.amount, 0.0);
    assert_eq!(cost.currency, "USD");
    let unknown: Result<SessionUpdate, _> =
        read_update(json!({"sessionUpdate": "hologram_update", "title": "x"}));
    assert!(unknown.is_err());
}

#[test]
fn an_update_tells_apart_untouched_and_cleared_content() {
    let untouched: Result<v1::ToolCallUpdate, _> =
        serde_json::from_value(json!({"toolCallId": "call_001", "status": "completed"}));
    let cleared: Result<v1::ToolCallUpdate, _> =
        serde_json::from_value(json!({"toolCallId": "call_001", "content": []}));
    assert_eq!(
        untouched.ok().and_then(|update| update.fields.content),
        None
    );
    assert_eq!(
        cleared.ok().and_then(|update| update.fields.content),
        Some(Vec::new())
    );
}

#[test]
fn a_notice_reads_and_keeps_an_unknown_severity() {
    let SessionUpdate::Notice(notice) = update(json!({
        "sessionUpdate": "notice", "severity": "warning", "title": "Careful"
    })) else {
        unreachable!("a notice reads");
    };
    assert_eq!(notice.severity, NoticeSeverity::Warning);
    assert_eq!(notice.title, "Careful");
    assert_eq!(notice.description, None);
    let SessionUpdate::Notice(notice) = update(json!({
        "sessionUpdate": "notice", "severity": "future", "title": "Later", "description": "Details"
    })) else {
        unreachable!("a notice reads");
    };
    assert_eq!(notice.severity, NoticeSeverity::Other("future".to_owned()));
    assert_eq!(notice.description.as_deref(), Some("Details"));
    assert_eq!(
        serde_json::to_value(notice.severity).ok(),
        Some(json!("future"))
    );
}

#[test]
fn a_compaction_update_tells_apart_omitted_cleared_and_set_patches() {
    let SessionUpdate::CompactionUpdate(untouched) = update(json!({
        "sessionUpdate": "compaction_update", "compactionId": "c1", "status": "in_progress"
    })) else {
        unreachable!("a compaction reads");
    };
    assert_eq!(untouched.compaction_id, CompactionId::new("c1"));
    assert_eq!(untouched.status, CompactionStatus::InProgress);
    assert_eq!(untouched.summary, MaybeUndefined::Undefined);
    assert_eq!(untouched.error, MaybeUndefined::Undefined);
    let SessionUpdate::CompactionUpdate(cleared) = update(json!({
        "sessionUpdate": "compaction_update", "compactionId": "c1", "status": "future",
        "summary": null, "error": null
    })) else {
        unreachable!("a compaction reads");
    };
    assert_eq!(cleared.status, CompactionStatus::Other("future".to_owned()));
    assert_eq!(cleared.summary, MaybeUndefined::Null);
    assert_eq!(cleared.error, MaybeUndefined::Null);
    let SessionUpdate::CompactionUpdate(set) = update(json!({
        "sessionUpdate": "compaction_update", "compactionId": "c1", "status": "completed",
        "summary": [{"type": "text", "text": "kept"}, {"type": "hologram"}],
        "error": "bad"
    })) else {
        unreachable!("a compaction reads");
    };
    assert_eq!(
        set.summary,
        MaybeUndefined::Value(vec![ContentBlock::Text(v1::TextContent::new("kept"))])
    );
    assert_eq!(set.error, MaybeUndefined::Value("bad".to_owned()));
    let SessionUpdate::CompactionSummaryChunk(chunk) = update(json!({
        "sessionUpdate": "compaction_summary_chunk", "compactionId": "c1",
        "content": {"type": "text", "text": "more"}
    })) else {
        unreachable!("a compaction chunk reads");
    };
    assert_eq!(chunk.compaction_id, CompactionId::new("c1"));
    let untouched = serde_json::from_value::<CompactionUpdate>(json!({
        "compactionId": "c1", "status": "in_progress"
    }));
    assert!(untouched.is_ok());
}

#[test]
fn plan_updates_read_items_markdown_and_unknown_types_are_skipped() {
    let SessionUpdate::PlanUpdate(items) = update(json!({
        "sessionUpdate": "plan_update",
        "plan": {"type": "items", "planId": "p1", "entries": [
            {"content": "Do", "priority": "high", "status": "pending"},
            {"broken": true}
        ]}
    })) else {
        unreachable!("a plan update reads");
    };
    let v1::PlanUpdateContent::Items(items) = items.plan else {
        unreachable!("an items plan reads");
    };
    assert_eq!(items.plan_id.0.as_ref(), "p1");
    assert_eq!(items.entries.len(), 1);
    assert_eq!(items.entries[0].content, "Do");
    assert_eq!(items.entries[0].priority, PlanEntryPriority::High);
    assert_eq!(items.entries[0].status, PlanEntryStatus::Pending);
    let SessionUpdate::PlanUpdate(markdown) = update(json!({
        "sessionUpdate": "plan_update",
        "plan": {"type": "markdown", "planId": "p2", "content": "# Plan", "path": "/w/PLAN.md"}
    })) else {
        unreachable!("a plan update reads");
    };
    let v1::PlanUpdateContent::Markdown(markdown) = markdown.plan else {
        unreachable!("a markdown plan reads");
    };
    assert_eq!(markdown.plan_id.0.as_ref(), "p2");
    assert_eq!(markdown.content, "# Plan");
    assert_eq!(markdown.path, Some(std::path::PathBuf::from("/w/PLAN.md")));
    let unknown: Result<SessionUpdate, _> = read_update(json!({
        "sessionUpdate": "plan_update", "plan": {"type": "future", "planId": "p3"}
    }));
    assert!(unknown.is_err());
    let SessionUpdate::PlanRemoved(removed) = update(json!({
        "sessionUpdate": "plan_removed", "planId": "p1"
    })) else {
        unreachable!("a plan removal reads");
    };
    assert_eq!(removed.plan_id.0.as_ref(), "p1");
}

#[test]
fn a_subagent_update_tells_apart_patches_and_keeps_unknown_states_and_reasons() {
    let SessionUpdate::SubagentUpdate(announce) = update(json!({
        "sessionUpdate": "subagent_update", "sessionId": "child",
        "title": "Worker", "capabilities": {"cancel": {}}, "cwd": "/work/child"
    })) else {
        unreachable!("a subagent update reads");
    };
    let SubagentUpdate {
        session_id,
        title,
        description,
        capabilities,
        state,
        cwd,
        ..
    } = announce;
    assert_eq!(session_id.0.as_ref(), "child");
    assert_eq!(title, MaybeUndefined::Value("Worker".to_owned()));
    assert_eq!(description, MaybeUndefined::Undefined);
    let MaybeUndefined::Value(capabilities) = capabilities else {
        unreachable!("the capabilities patch is set");
    };
    assert!(matches!(
        capabilities,
        SubagentSessionCapabilities {
            cancel: Some(_),
            ..
        }
    ));
    assert_eq!(state, MaybeUndefined::Undefined);
    assert_eq!(
        cwd,
        MaybeUndefined::Value(std::path::PathBuf::from("/work/child"))
    );
    let SessionUpdate::SubagentUpdate(cleared) = update(json!({
        "sessionUpdate": "subagent_update", "sessionId": "child",
        "title": null, "description": null, "capabilities": null, "state": null, "cwd": null
    })) else {
        unreachable!("a subagent update reads");
    };
    assert_eq!(cleared.title, MaybeUndefined::Null);
    assert_eq!(cleared.description, MaybeUndefined::Null);
    assert_eq!(cleared.capabilities, MaybeUndefined::Null);
    assert_eq!(cleared.state, MaybeUndefined::Null);
    assert_eq!(cleared.cwd, MaybeUndefined::Null);
    let SessionUpdate::SubagentUpdate(stateful) = update(json!({
        "sessionUpdate": "subagent_update", "sessionId": "child",
        "state": {"state": "idle", "stopReason": "error", "error": {"code": -32000, "message": "boom"}}
    })) else {
        unreachable!("a subagent update reads");
    };
    let MaybeUndefined::Value(StateUpdate::Idle(idle)) = stateful.state else {
        unreachable!("the idle state reads");
    };
    let Some(IdleStopReason::Error(reason)) = idle.stop_reason else {
        unreachable!("the error reason reads");
    };
    let error: &Error = reason
        .error
        .as_deref()
        .unwrap_or_else(|| unreachable!("the error details read"));
    assert_eq!(i32::from(error.code), -32000);
    assert_eq!(error.message, "boom");
    let SessionUpdate::SubagentUpdate(unknown) = update(json!({
        "sessionUpdate": "subagent_update", "sessionId": "child",
        "state": {"state": "_custom", "stopReason": "future", "payload": 1}
    })) else {
        unreachable!("a subagent update reads");
    };
    let MaybeUndefined::Value(StateUpdate::Other(other)) = &unknown.state else {
        unreachable!("the unknown state reads");
    };
    assert_eq!(other.state, "_custom");
    assert_eq!(other.fields.get("stopReason"), Some(&json!("future")));
    assert_eq!(other.fields.get("payload"), Some(&json!(1)));
}

#[test]
fn session_messages_read_patches_and_chunks() {
    let SessionUpdate::SessionMessage(message) = update(json!({
        "sessionUpdate": "session_message", "messageId": "m1",
        "senderSessionId": "parent", "recipientSessionId": "child",
        "content": [{"type": "text", "text": "go"}, {"type": "hologram"}]
    })) else {
        unreachable!("a session message reads");
    };
    assert_eq!(message.message_id, MessageId::new("m1"));
    assert_eq!(
        message.sender_session_id,
        MaybeUndefined::Value(SessionId::new("parent"))
    );
    assert_eq!(
        message.recipient_session_id,
        MaybeUndefined::Value(SessionId::new("child"))
    );
    assert_eq!(message.sender_message_id, MaybeUndefined::Undefined);
    assert_eq!(
        message.content,
        MaybeUndefined::Value(vec![ContentBlock::Text(v1::TextContent::new("go"))])
    );
    let SessionUpdate::SessionMessage(cleared) = update(json!({
        "sessionUpdate": "session_message", "messageId": "m1",
        "senderSessionId": null, "content": null
    })) else {
        unreachable!("a session message reads");
    };
    assert_eq!(cleared.sender_session_id, MaybeUndefined::Null);
    assert_eq!(cleared.content, MaybeUndefined::Null);
    let SessionUpdate::SessionMessageChunk(chunk) = update(json!({
        "sessionUpdate": "session_message_chunk", "messageId": "m1",
        "content": {"type": "text", "text": "more"}
    })) else {
        unreachable!("a session message chunk reads");
    };
    assert_eq!(chunk.message_id, MessageId::new("m1"));
}

#[test]
fn an_unknown_tool_status_is_ignored_instead_of_dropping_the_update() {
    let call = update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "c1", "title": "Read", "status": "teleport"
    }));
    let SessionUpdate::ToolCall(call) = call else {
        unreachable!("a tool call reads");
    };
    assert_eq!(call.status, ToolCallStatus::Pending);
    let patch = update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "c1", "title": "Read again",
        "status": "teleport"
    }));
    let SessionUpdate::ToolCallUpdate(patch) = patch else {
        unreachable!("a tool update reads");
    };
    assert_eq!(patch.fields.status, None);
    assert_eq!(patch.fields.title.as_deref(), Some("Read again"));
    let known = update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed"
    }));
    let SessionUpdate::ToolCallUpdate(known) = known else {
        unreachable!("a tool update reads");
    };
    assert_eq!(known.fields.status, Some(ToolCallStatus::Completed));
}

#[test]
fn listing_drops_unreadable_sessions_and_keeps_its_wire_shapes() {
    let listed: Result<v1::ListSessionsResponse, _> = serde_json::from_value(json!({
        "sessions": [
            {"sessionId": "sess_1", "cwd": "/work", "title": "Fix", "updatedAt": "2025-10-29T14:22:15Z"},
            {"sessionId": "sess_2", "cwd": "/other"},
            {"bad": true}
        ],
        "nextCursor": "page-2"
    }));
    let listed = listed.unwrap_or_else(|error| unreachable!("the list reads: {error}"));
    assert_eq!(listed.sessions.len(), 2);
    assert_eq!(listed.sessions[0].title.as_deref(), Some("Fix"));
    assert_eq!(
        listed.sessions[0].updated_at.as_deref(),
        Some("2025-10-29T14:22:15Z")
    );
    assert_eq!(listed.next_cursor.as_deref(), Some("page-2"));
    let mut request = v1::ListSessionsRequest::new();
    request.cwd = Some(std::path::PathBuf::from("/work"));
    assert_eq!(
        serde_json::to_value(&request).ok(),
        Some(json!({"cwd": "/work"}))
    );
    let title = v1::SetSessionTitleRequest::new(SessionId::new("sess_1"), "Rename");
    assert_eq!(
        serde_json::to_value(&title).ok(),
        Some(json!({"sessionId": "sess_1", "title": "Rename"}))
    );
    let response: v1::SetSessionTitleResponse = serde_json::from_value(json!({"title": "Rename"}))
        .unwrap_or_else(|error| unreachable!("the title reads: {error}"));
    assert_eq!(response.title, "Rename");
    let delete = v1::DeleteSessionRequest::new(SessionId::new("sess_1"));
    assert_eq!(
        serde_json::to_value(&delete).ok(),
        Some(json!({"sessionId": "sess_1"}))
    );
}

#[test]
fn session_options_read_modes_and_config_options_without_a_session_id_when_new() {
    let request = v1::SessionOptionsRequest::new("/work");
    assert_eq!(
        serde_json::to_value(&request).ok(),
        Some(json!({"cwd": "/work"}))
    );
    let existing = v1::SessionOptionsRequest::new("/work").session_id(SessionId::new("sess_1"));
    assert_eq!(
        serde_json::to_value(&existing).ok(),
        Some(json!({"cwd": "/work", "sessionId": "sess_1"}))
    );
    let response: v1::SessionOptionsResponse = serde_json::from_value(json!({
        "modes": {"currentModeId": "ask", "availableModes": [{"id": "ask", "name": "Ask"}]},
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select",
             "currentValue": "one", "options": [{"value": "one", "name": "One"}]}
        ]
    }))
    .unwrap_or_default();
    assert_eq!(response.config_options.as_ref().map_or(0, Vec::len), 1);
    assert!(response.modes.is_some());
}

#[test]
fn unreadable_config_choices_are_dropped_one_by_one_and_groups_flatten() {
    let mut value = json!({
        "configOptions": [
            {"id": "mode", "name": "Mode", "type": "select", "currentValue": "c",
             "options": [
                {"value": "a", "name": "A"},
                {"bad": true},
                {"group": "g", "name": "G", "options": [
                    {"value": "b", "name": "B"},
                    {"nope": 1}
                ]},
                {"value": "c", "name": "C"}
             ]}
        ]
    });
    clean_config_options(&mut value);
    let response: v1::SetSessionConfigOptionResponse = serde_json::from_value(value)
        .unwrap_or_else(|error| unreachable!("the options read: {error}"));
    let option = &response.config_options[0];
    let v1::SessionConfigKind::Select(select) = &option.kind else {
        unreachable!("the mode is a select");
    };
    let v1::SessionConfigSelectOptions::Ungrouped(choices) = &select.options else {
        unreachable!("the choices flatten");
    };
    let values: Vec<&str> = choices
        .iter()
        .map(|choice| choice.value.0.as_ref())
        .collect();
    assert_eq!(values, ["a", "b", "c"]);
    let mut permission = json!({
        "options": [{"optionId": "allow", "name": "Allow", "kind": "allow_once"}]
    });
    let untouched = permission.clone();
    clean_config_options(&mut permission);
    assert_eq!(permission, untouched);
}

#[test]
fn a_subagent_cancel_capability_reads_from_a_flag_or_an_object() {
    for capability in [json!({}), json!(true)] {
        let SessionUpdate::SubagentUpdate(update) = update(json!({
            "sessionUpdate": "subagent_update", "sessionId": "child",
            "capabilities": {"cancel": capability}
        })) else {
            unreachable!("a subagent update reads");
        };
        let MaybeUndefined::Value(capabilities) = update.capabilities else {
            unreachable!("the capabilities patch is set");
        };
        assert!(capabilities.cancel.is_some());
    }
    let SessionUpdate::SubagentUpdate(update) = update(json!({
        "sessionUpdate": "subagent_update", "sessionId": "child",
        "capabilities": {"cancel": false}
    })) else {
        unreachable!("a subagent update reads");
    };
    let MaybeUndefined::Value(capabilities) = update.capabilities else {
        unreachable!("the capabilities patch is set");
    };
    assert!(capabilities.cancel.is_none());
}

#[test]
fn plan_entries_with_unknown_priority_or_status_are_kept() {
    let SessionUpdate::PlanUpdate(plan) = update(json!({
        "sessionUpdate": "plan_update",
        "plan": {"type": "items", "planId": "p1", "entries": [
            {"content": "Future", "priority": "urgent", "status": "blocked"},
            {"content": "Known", "priority": "high", "status": "completed"}
        ]}
    })) else {
        unreachable!("a plan update reads");
    };
    let v1::PlanUpdateContent::Items(plan) = plan.plan else {
        unreachable!("an items plan reads");
    };
    assert_eq!(plan.entries.len(), 2);
    assert_eq!(plan.entries[0].content, "Future");
    assert_eq!(plan.entries[0].status, PlanEntryStatus::Pending);
    assert_eq!(plan.entries[0].priority, PlanEntryPriority::Medium);
    assert_eq!(plan.entries[1].status, PlanEntryStatus::Completed);
    assert_eq!(plan.entries[1].priority, PlanEntryPriority::High);
    let SessionUpdate::Plan(plan) = update(json!({
        "sessionUpdate": "plan",
        "entries": [{"content": "Future", "priority": "urgent", "status": "blocked"}]
    })) else {
        unreachable!("a plan reads");
    };
    assert_eq!(plan.entries.len(), 1);
    assert_eq!(plan.entries[0].status, PlanEntryStatus::Pending);
}

#[test]
fn deeply_nested_choices_are_cleaned_once_per_level() {
    const LEVELS: usize = 60;
    let mut value = json!({"type": "select", "name": "leaf", "value": "leaf", "options": []});
    for _ in 0..LEVELS {
        value = json!({"type": "select", "name": "n", "value": "v", "options": [value]});
    }
    let expected = value.clone();
    clean_config_options(&mut value);
    assert_eq!(value, expected);
}
