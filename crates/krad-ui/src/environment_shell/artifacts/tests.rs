use super::*;
use krad_domain::ToolKind;
use serde_json::{json, Map};

fn call(name: &str) -> ToolCall {
    ToolCall {
        id: None,
        name: name.to_owned(),
        kind: ToolKind::Other,
        summary: String::new(),
        edits: Vec::new(),
    }
}

fn output(text: &str) -> ShownOutput {
    ShownOutput {
        text: text.to_owned(),
        failure: None,
    }
}

#[test]
fn a_written_artifact_is_read_from_the_tool_s_answer_whatever_the_harness_calls_it() {
    let answer = output(r#"{"artifact_id":"art_4","version":2,"hash":"abc"}"#);
    let written = Some(WrittenArtifact {
        artifact: ArtifactId::new("art_4".to_owned()),
        version: 2,
    });
    for name in ["update_artifact", "mcp__krad_code__update_artifact"] {
        assert_eq!(written_artifact(&call(name), Some(&answer)), written);
    }
}

#[test]
fn reads_failures_and_other_tools_show_no_card() {
    let answer = output(r#"{"artifact_id":"art_4","version":2}"#);
    assert_eq!(
        written_artifact(&call("read_artifact"), Some(&answer)),
        None
    );
    assert_eq!(written_artifact(&call("Bash"), Some(&answer)), None);
    let failed = output(r#"{"ok":false,"errors":[]}"#);
    assert_eq!(
        written_artifact(&call("create_artifact"), Some(&failed)),
        None
    );
    assert_eq!(written_artifact(&call("create_artifact"), None), None);
}

#[test]
fn an_action_reaches_the_chat_naming_its_artifact_version_and_context() {
    let mut context = Map::new();
    context.insert("region".to_owned(), json!("NA"));
    let action = ActionPayload {
        name: "generate_cohort_breakdown".to_owned(),
        user_message: None,
        surface_id: "art_12".to_owned(),
        source_component_id: "btn_cohorts".to_owned(),
        timestamp: String::new(),
        context,
        metadata: None,
    };
    assert_eq!(
        action_prompt(&ArtifactId::new("art_12".to_owned()), 3, &action),
        "[artifact art_12 v3] action \"generate_cohort_breakdown\" from btn_cohorts\ncontext: {\"region\":\"NA\"}"
    );
}
