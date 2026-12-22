use super::notice::NoticeSeverity;
use super::subagent::SubagentSessionCapabilities;
use super::*;
use crate::acp::ids::{CompactionId, MessageId, PlanId};
use serde_json::json;

#[test]
fn a_tool_call_keeps_its_readable_content_and_an_unknown_kind_reads_as_other() {
    let update: Result<SessionUpdate, _> = serde_json::from_value(json!({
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
    let Ok(SessionUpdate::ToolCall(call)) = update else {
        unreachable!("the tool call reads: {update:?}");
    };
    assert_eq!(call.kind, ToolKind::Other);
    assert_eq!(call.status, ToolCallStatus::InProgress);
    assert_eq!(call.content.len(), 3);
    assert!(matches!(
        &call.content[1],
        ToolCallContent::Terminal { terminal_id } if terminal_id.0 == "term_xyz789"
    ));
    assert!(matches!(
        &call.content[2],
        ToolCallContent::Session(reference) if reference.session_id.0 == "sess_child_1"
    ));
    assert_eq!(call.locations[0].line, Some(3));
}

#[test]
fn usage_reads_and_an_unknown_update_is_kept_as_unknown() {
    let usage: Result<SessionUpdate, _> = serde_json::from_value(json!({
        "sessionUpdate": "usage_update", "used": 9761, "size": 200_000,
        "cost": {"amount": 0, "currency": "USD"}
    }));
    let unknown: Result<SessionUpdate, _> =
        serde_json::from_value(json!({"sessionUpdate": "hologram_update", "title": "x"}));
    assert_eq!(
        usage.ok(),
        Some(SessionUpdate::UsageUpdate(UsageUpdate {
            used: 9761,
            size: 200_000,
            cost: Some(SessionCost {
                amount: 0.0,
                currency: "USD".to_owned()
            }),
        }))
    );
    assert_eq!(unknown.ok(), Some(SessionUpdate::Unknown));
}

#[test]
fn an_update_tells_apart_untouched_and_cleared_content() {
    let untouched: Result<ToolCallUpdate, _> =
        serde_json::from_value(json!({"toolCallId": "call_001", "status": "completed"}));
    let cleared: Result<ToolCallUpdate, _> =
        serde_json::from_value(json!({"toolCallId": "call_001", "content": []}));
    assert_eq!(untouched.ok().and_then(|update| update.content), None);
    assert_eq!(
        cleared.ok().and_then(|update| update.content),
        Some(Vec::new())
    );
}

fn update(value: serde_json::Value) -> SessionUpdate {
    serde_json::from_value(value).unwrap_or_else(|error| unreachable!("a valid update: {error}"))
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
    assert_eq!(untouched.compaction_id, CompactionId("c1".to_owned()));
    assert_eq!(untouched.status, CompactionStatus::InProgress);
    assert_eq!(untouched.summary, Patch::Unchanged);
    assert_eq!(untouched.error, Patch::Unchanged);
    let SessionUpdate::CompactionUpdate(cleared) = update(json!({
        "sessionUpdate": "compaction_update", "compactionId": "c1", "status": "future",
        "summary": null, "error": null
    })) else {
        unreachable!("a compaction reads");
    };
    assert_eq!(cleared.status, CompactionStatus::Other("future".to_owned()));
    assert_eq!(cleared.summary, Patch::Cleared);
    assert_eq!(cleared.error, Patch::Cleared);
    let SessionUpdate::CompactionUpdate(set) = update(json!({
        "sessionUpdate": "compaction_update", "compactionId": "c1", "status": "completed",
        "summary": [{"type": "text", "text": "kept"}, {"type": "hologram"}],
        "error": "bad"
    })) else {
        unreachable!("a compaction reads");
    };
    assert_eq!(
        set.summary,
        Patch::Set(vec![ContentBlock::Text(crate::acp::content::TextContent {
            text: "kept".to_owned()
        })])
    );
    assert_eq!(set.error, Patch::Set("bad".to_owned()));
    let SessionUpdate::CompactionSummaryChunk(chunk) = update(json!({
        "sessionUpdate": "compaction_summary_chunk", "compactionId": "c1",
        "content": {"type": "text", "text": "more"}
    })) else {
        unreachable!("a compaction chunk reads");
    };
    assert_eq!(chunk.compaction_id, CompactionId("c1".to_owned()));
}

#[test]
fn plan_updates_read_items_markdown_and_unknown_types() {
    let SessionUpdate::PlanUpdate(items) = update(json!({
        "sessionUpdate": "plan_update",
        "plan": {"type": "items", "planId": "p1", "entries": [
            {"content": "Do", "priority": "high", "status": "pending"},
            {"broken": true}
        ]}
    })) else {
        unreachable!("a plan update reads");
    };
    assert_eq!(
        items.plan,
        PlanUpdateContent::Items {
            plan_id: PlanId("p1".to_owned()),
            entries: vec![PlanEntry {
                content: "Do".to_owned(),
                priority: PlanEntryPriority::High,
                status: PlanEntryStatus::Pending,
            }],
        }
    );
    let SessionUpdate::PlanUpdate(markdown) = update(json!({
        "sessionUpdate": "plan_update",
        "plan": {"type": "markdown", "planId": "p2", "content": "# Plan", "path": "/w/PLAN.md"}
    })) else {
        unreachable!("a plan update reads");
    };
    assert_eq!(
        markdown.plan,
        PlanUpdateContent::Markdown {
            plan_id: PlanId("p2".to_owned()),
            content: "# Plan".to_owned(),
            path: Some(std::path::PathBuf::from("/w/PLAN.md")),
        }
    );
    let SessionUpdate::PlanUpdate(unknown) = update(json!({
        "sessionUpdate": "plan_update", "plan": {"type": "future", "planId": "p3"}
    })) else {
        unreachable!("a plan update reads");
    };
    assert_eq!(unknown.plan, PlanUpdateContent::Unknown);
    let SessionUpdate::PlanRemoved(removed) = update(json!({
        "sessionUpdate": "plan_removed", "planId": "p1"
    })) else {
        unreachable!("a plan removal reads");
    };
    assert_eq!(removed.plan_id, PlanId("p1".to_owned()));
}

#[test]
fn a_subagent_update_tells_apart_patches_and_keeps_unknown_states_and_reasons() {
    let SessionUpdate::SubagentUpdate(announce) = update(json!({
        "sessionUpdate": "subagent_update", "sessionId": "child",
        "title": "Worker", "capabilities": {"cancel": {}}, "cwd": "/work/child"
    })) else {
        unreachable!("a subagent update reads");
    };
    assert_eq!(announce.session_id.0, "child");
    assert_eq!(announce.title, Patch::Set("Worker".to_owned()));
    assert_eq!(announce.description, Patch::Unchanged);
    assert_eq!(
        announce.capabilities,
        Patch::Set(SubagentSessionCapabilities { cancel: true })
    );
    assert_eq!(announce.state, Patch::Unchanged);
    assert_eq!(
        announce.cwd,
        Patch::Set(std::path::PathBuf::from("/work/child"))
    );
    let SessionUpdate::SubagentUpdate(cleared) = update(json!({
        "sessionUpdate": "subagent_update", "sessionId": "child",
        "title": null, "description": null, "capabilities": null, "state": null, "cwd": null
    })) else {
        unreachable!("a subagent update reads");
    };
    assert_eq!(cleared.title, Patch::Cleared);
    assert_eq!(cleared.description, Patch::Cleared);
    assert_eq!(cleared.capabilities, Patch::Cleared);
    assert_eq!(cleared.state, Patch::Cleared);
    assert_eq!(cleared.cwd, Patch::Cleared);
    let SessionUpdate::SubagentUpdate(stateful) = update(json!({
        "sessionUpdate": "subagent_update", "sessionId": "child",
        "state": {"state": "idle", "stopReason": "error", "error": {"code": -32000, "message": "boom"}}
    })) else {
        unreachable!("a subagent update reads");
    };
    assert_eq!(
        stateful.state,
        Patch::Set(StateUpdate {
            state: SubagentState::Idle,
            stop_reason: Some(SubagentStopReason::Error),
            error: Some(crate::acp::rpc::RpcError::new(
                crate::acp::rpc::ErrorCode(-32000),
                "boom"
            )),
        })
    );
    let SessionUpdate::SubagentUpdate(unknown) = update(json!({
        "sessionUpdate": "subagent_update", "sessionId": "child",
        "state": {"state": "_custom", "stopReason": "future", "payload": 1}
    })) else {
        unreachable!("a subagent update reads");
    };
    assert_eq!(
        unknown.state,
        Patch::Set(StateUpdate {
            state: SubagentState::Other("_custom".to_owned()),
            stop_reason: Some(SubagentStopReason::Other("future".to_owned())),
            error: None,
        })
    );
    assert_eq!(
        serde_json::to_value(SubagentState::Other("_custom".to_owned())).ok(),
        Some(json!("_custom"))
    );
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
    assert_eq!(message.message_id, MessageId("m1".to_owned()));
    assert_eq!(
        message.sender_session_id,
        Patch::Set(SessionId("parent".to_owned()))
    );
    assert_eq!(
        message.recipient_session_id,
        Patch::Set(SessionId("child".to_owned()))
    );
    assert_eq!(message.sender_message_id, Patch::Unchanged);
    assert_eq!(
        message.content,
        Patch::Set(vec![ContentBlock::Text(crate::acp::content::TextContent {
            text: "go".to_owned()
        })])
    );
    let SessionUpdate::SessionMessage(cleared) = update(json!({
        "sessionUpdate": "session_message", "messageId": "m1",
        "senderSessionId": null, "content": null
    })) else {
        unreachable!("a session message reads");
    };
    assert_eq!(cleared.sender_session_id, Patch::Cleared);
    assert_eq!(cleared.content, Patch::Cleared);
    let SessionUpdate::SessionMessageChunk(chunk) = update(json!({
        "sessionUpdate": "session_message_chunk", "messageId": "m1",
        "content": {"type": "text", "text": "more"}
    })) else {
        unreachable!("a session message chunk reads");
    };
    assert_eq!(chunk.message_id, MessageId("m1".to_owned()));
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
    assert_eq!(patch.status, None);
    assert_eq!(patch.title.as_deref(), Some("Read again"));
    let known = update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed"
    }));
    let SessionUpdate::ToolCallUpdate(known) = known else {
        unreachable!("a tool update reads");
    };
    assert_eq!(known.status, Some(ToolCallStatus::Completed));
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
    let PlanUpdateContent::Items { entries, .. } = plan.plan else {
        unreachable!("an items plan reads");
    };
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].content, "Future");
    assert_eq!(entries[0].status, PlanEntryStatus::Pending);
    assert_eq!(entries[0].priority, PlanEntryPriority::Medium);
    assert_eq!(entries[1].status, PlanEntryStatus::Completed);
    assert_eq!(entries[1].priority, PlanEntryPriority::High);
    let SessionUpdate::Plan(plan) = update(json!({
        "sessionUpdate": "plan",
        "entries": [{"content": "Future", "priority": "urgent", "status": "blocked"}]
    })) else {
        unreachable!("a plan reads");
    };
    assert_eq!(plan.entries.len(), 1);
    assert_eq!(plan.entries[0].status, PlanEntryStatus::Pending);
}
