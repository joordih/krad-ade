use super::*;
use a2ui_core::{
    CreateSurfaceMessage, CreateSurfacePayload, MessageProcessor, StructuredError, PROTOCOL_VERSION,
};
use krad_domain::{ArtifactTab, CloudRunnerId, EnvironmentData, EnvironmentName, ToolKind};
use serde_json::{json, Map};
use std::collections::HashMap;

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
    let written = Some(ArtifactVersion {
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
fn the_sync_adopts_tabs_without_state_and_drops_state_without_a_node() {
    let name = EnvironmentName::new("main".to_owned());
    let place = ChatPlace::here(&name);
    let mut data = EnvironmentData::empty(name.clone());
    let tab = ArtifactTab {
        chat: TerminalId(2),
        artifact: ArtifactId::new("art_4".to_owned()),
    };
    let id = data.open_artifact_tab(None, tab.clone(), "Q3 report");
    let key = ArtifactKey::new(&place, id);

    let fresh = plan_artifact_tabs(&place, &data.nodes, &stated([]));
    assert_eq!(fresh.adopt, vec![(key.clone(), tab)]);
    assert_eq!(fresh.drop, Vec::new());

    let state = stated([key.clone()]);
    let kept = plan_artifact_tabs(&place, &data.nodes, &state);
    assert_eq!(kept.adopt, Vec::new());
    assert_eq!(kept.drop, Vec::new());
    assert!(kept.is_empty());

    let gone = plan_artifact_tabs(&place, &[], &state);
    assert_eq!(gone.adopt, Vec::new());
    assert_eq!(gone.drop, vec![key.clone()]);

    let elsewhere = EnvironmentName::new("other".to_owned());
    let other = plan_artifact_tabs(&ChatPlace::here(&elsewhere), &[], &state);
    assert_eq!(other.drop, Vec::new());
}

#[test]
fn the_same_chat_and_environment_in_two_runtimes_are_different_artifacts() {
    let name = EnvironmentName::new("main".to_owned());
    let chat = TerminalId(3);
    let here = ArtifactKey::new(&ChatPlace::here(&name), chat);
    let first = ArtifactKey::new(&ChatPlace::hosted(CloudRunnerId(2), name.clone()), chat);
    let second = ArtifactKey::new(&ChatPlace::hosted(CloudRunnerId(3), name.clone()), chat);
    assert_ne!(here, first);
    assert_ne!(first, second);
    assert_eq!(here.place.local(), Some(&name));
    assert_eq!(first.place.runner(), Some(CloudRunnerId(2)));
}

#[test]
fn a_card_on_a_hosted_chat_keeps_only_what_is_already_on_screen() {
    let place = ChatPlace::hosted(CloudRunnerId(2), EnvironmentName::new("main".to_owned()));
    let written = |artifact: &str, version: u64| ArtifactVersion {
        artifact: ArtifactId::new(artifact.to_owned()),
        version,
    };
    let mut shown = ShownArtifact::new(
        &place,
        TerminalId(3),
        ArtifactId::new("art_4".to_owned()),
        Some(2),
    );
    assert!(already_showing(&shown, &written("art_4", 2)));
    assert!(!already_showing(&shown, &written("art_4", 3)));
    assert!(!already_showing(&shown, &written("art_5", 2)));
    shown.load = ArtifactLoad::Failed(String::new());
    assert!(!already_showing(&shown, &written("art_4", 2)));
}

#[test]
fn a_hosted_change_follows_the_artifact_only_while_it_shows_the_latest() {
    let place = ChatPlace::hosted(CloudRunnerId(2), EnvironmentName::new("main".to_owned()));
    let artifact = ArtifactId::new("art_4".to_owned());
    let mut shown = ShownArtifact::new(&place, TerminalId(3), artifact.clone(), None);
    assert!(!follows_artifact(&shown, &artifact));
    shown.load = ArtifactLoad::Failed(String::new());
    assert!(follows_artifact(&shown, &artifact));
    assert!(!follows_artifact(
        &shown,
        &ArtifactId::new("art_5".to_owned())
    ));
}

#[test]
fn the_state_of_a_hosted_artifact_is_released_with_its_chat() {
    let here = EnvironmentName::new("main".to_owned());
    let place = ChatPlace::hosted(CloudRunnerId(2), here.clone());
    let key = ArtifactKey::new(&place, TerminalId(3));
    let state = stated([key.clone()]);
    let loaded = |environment: &EnvironmentName| environment == &here;
    assert_eq!(stale_artifacts(&state, loaded, Some(&key)), Vec::new());
    assert_eq!(stale_artifacts(&state, loaded, None), vec![key.clone()]);
    let other = ArtifactKey::new(&place, TerminalId(4));
    assert_eq!(
        stale_artifacts(&state, loaded, Some(&other)),
        vec![key.clone()]
    );
}

#[test]
fn a_local_artifact_is_released_with_its_environment() {
    let here = EnvironmentName::new("main".to_owned());
    let key = ArtifactKey::new(&ChatPlace::here(&here), TerminalId(3));
    let state = stated([key.clone()]);
    assert_eq!(
        stale_artifacts(&state, |environment| environment == &here, None),
        Vec::new()
    );
    assert_eq!(stale_artifacts(&state, |_| false, None), vec![key]);
}

#[test]
fn a_read_retitles_the_tab_only_when_its_title_is_new_and_not_empty() {
    assert!(retitles("rom_review", "Hola"));
    assert!(!retitles("Hola", "Hola"));
    assert!(!retitles("rom_review", ""));
}

#[test]
fn only_a_tab_that_shows_the_latest_version_follows_a_new_one() {
    assert!(shows_the_latest(&[1, 3, 2], 3));
    assert!(!shows_the_latest(&[1, 3, 2], 1));
    assert!(!shows_the_latest(&[], 1));
    assert!(!wants_the_newest(&ArtifactLoad::Reading));
    assert!(wants_the_newest(&ArtifactLoad::Failed(String::new())));
}

#[test]
fn a_card_only_reloads_a_tab_that_shows_another_version_or_has_none() {
    assert_eq!(display_version(&ArtifactLoad::Reading, Some(2)), Some(2));
    assert_eq!(display_version(&ArtifactLoad::Reading, None), None);
    assert_eq!(
        display_version(&ArtifactLoad::Failed(String::new()), Some(2)),
        None
    );
    assert!(shows_version(&ArtifactLoad::Reading, Some(2), 2));
    assert!(!shows_version(&ArtifactLoad::Reading, None, 2));
    assert!(!shows_version(
        &ArtifactLoad::Failed(String::new()),
        Some(2),
        2
    ));
}

#[test]
fn a_tab_deletes_its_surface_so_the_same_artifact_can_be_shown_again() -> Result<(), String> {
    let mut processor = MessageProcessor::with_defaults().map_err(|error| error.to_string())?;
    let create = surface_message("art_16")?;
    processor
        .apply_batch(std::slice::from_ref(&create))
        .map_err(|errors| failure(&errors))?;
    let deleted =
        delete_surface_messages(&["art_16".to_owned()]).map_err(|error| error.to_string())?;
    processor
        .apply_batch(&deleted)
        .map_err(|errors| failure(&errors))?;
    assert!(!processor.surfaces().contains("art_16"));
    processor
        .apply_batch(&[create])
        .map_err(|errors| failure(&errors))?;
    assert!(processor.surfaces().contains("art_16"));
    Ok(())
}

fn surface_message(surface_id: &str) -> Result<Value, String> {
    serde_json::to_value(CreateSurfaceMessage {
        version: PROTOCOL_VERSION.to_owned(),
        create_surface: CreateSurfacePayload {
            surface_id: surface_id.to_owned(),
            catalog_id: None,
            send_data_model: None,
            components: None,
            data_model: None,
            metadata: None,
        },
    })
    .map_err(|error| error.to_string())
}

fn failure(errors: &[StructuredError]) -> String {
    format!("{errors:?}")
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

fn stated(keys: impl IntoIterator<Item = ArtifactKey>) -> HashMap<ArtifactKey, ShownArtifact> {
    keys.into_iter()
        .map(|key| {
            let shown = ShownArtifact::new(
                &key.place,
                TerminalId(2),
                ArtifactId::new("art_4".to_owned()),
                None,
            );
            (key, shown)
        })
        .collect()
}
