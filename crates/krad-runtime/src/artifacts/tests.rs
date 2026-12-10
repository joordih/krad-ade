use super::*;
use a2ui_llm::InMemoryArtifactStore;
use krad_domain::agents_api::CREATE_ARTIFACT_TOOL;
use krad_domain::{EnvironmentName, TerminalId};
use serde_json::json;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn settings(switch: ArtifactsSwitch) -> Settings {
    Settings {
        artifacts: switch,
        ..Settings::default()
    }
}

fn handler() -> Result<(ToolHandler, Arc<InMemoryArtifactStore>), a2ui_core::A2uiError> {
    let store = Arc::new(InMemoryArtifactStore::new());
    let handler = ToolHandler::new(
        CatalogRegistry::with_defaults()?,
        Limits::default(),
        Arc::clone(&store) as Arc<dyn ArtifactStore>,
    );
    Ok((handler, store))
}

fn report() -> Value {
    json!({
        "title": "Q1 Sales",
        "catalog_id": BASIC_CATALOG_ID,
        "messages": [{
            "version": "1.0",
            "createSurface": {
                "surfaceId": "draft",
                "catalogId": BASIC_CATALOG_ID,
                "components": [{ "id": "root", "component": "Text", "text": "Revenue grew 12%" }]
            }
        }]
    })
}

fn chat() -> AgentRef {
    AgentRef {
        environment: EnvironmentName::new("main".to_owned()),
        terminal: TerminalId(3),
    }
}

#[test]
fn artifacts_offer_nothing_until_settings_turn_them_on() {
    let dir = std::env::temp_dir().join(format!("krad-runtime-artifacts-{}", std::process::id()));
    let artifacts = Artifacts::new(Some(ArtifactFiles::new(&dir)));
    let off = settings(ArtifactsSwitch::Off);
    assert_eq!(artifacts.tools(&off), Vec::new());
    assert_eq!(artifacts.prompt(&off), None);
    let on = settings(ArtifactsSwitch::On);
    let names: Vec<String> = artifacts
        .tools(&on)
        .into_iter()
        .map(|tool| tool.name)
        .collect();
    assert_eq!(
        names,
        krad_domain::agents_api::ARTIFACT_TOOLS
            .map(str::to_owned)
            .to_vec()
    );
    let prompt = artifacts.prompt(&on).unwrap_or_default();
    assert!(prompt.starts_with(KRAD_ARTIFACTS_GUIDANCE));
    assert!(prompt.len() > KRAD_ARTIFACTS_GUIDANCE.len());
    assert_eq!(Artifacts::new(None).tools(&on), Vec::new());
}

#[test]
fn a_created_artifact_is_announced_with_its_title_and_chat() -> TestResult {
    let (handler, store) = handler()?;
    let outcome = handler.handle_tool_call(CREATE_ARTIFACT_TOOL, report());
    assert_eq!(tool_answer(&outcome).outcome, ArtifactToolOutcome::Done);
    let changed = changed_by(CREATE_ARTIFACT_TOOL, &outcome, store.as_ref(), Some(chat()));
    assert_eq!(
        changed,
        Some(ArtifactChanged {
            artifact: ArtifactId::new("art_1".to_owned()),
            version: 1,
            title: "Q1 Sales".to_owned(),
            chat: Some(chat()),
        })
    );
    Ok(())
}

#[test]
fn reading_or_failing_announces_nothing_and_a_failure_is_marked() -> TestResult {
    let (handler, store) = handler()?;
    let created = handler.handle_tool_call(CREATE_ARTIFACT_TOOL, report());
    let read = handler.handle_tool_call("read_artifact", json!({ "artifact_id": "art_1" }));
    assert_eq!(
        changed_by("read_artifact", &read, store.as_ref(), None),
        None
    );
    let broken = handler.handle_tool_call(CREATE_ARTIFACT_TOOL, json!({ "title": "No messages" }));
    assert_eq!(tool_answer(&broken).outcome, ArtifactToolOutcome::Failed);
    assert_eq!(
        changed_by(CREATE_ARTIFACT_TOOL, &broken, store.as_ref(), None),
        None
    );
    assert!(created.is_ok());
    Ok(())
}

#[test]
fn an_artifact_is_shown_at_its_latest_or_asked_version_with_every_version() -> TestResult {
    let (handler, store) = handler()?;
    let outcome = handler.handle_tool_call(CREATE_ARTIFACT_TOOL, report());
    assert!(outcome.is_ok());
    let artifact = ArtifactId::new("art_1".to_owned());
    assert!(matches!(
        shown(store.as_ref(), &artifact, None, None),
        Answer::Artifact(latest)
            if latest.version == 1
                && latest.versions == vec![1]
                && latest.images.is_empty()
                && latest.snapshot["createSurface"]["surfaceId"] == json!("art_1")
    ));
    assert!(matches!(
        shown(store.as_ref(), &artifact, Some(9), None),
        Answer::Failed {
            code: ErrorCode::NotFound,
            ..
        }
    ));
    Ok(())
}

#[test]
fn the_app_s_tool_catalog_carries_the_artifact_tools_and_nothing_else_changes() {
    use krad_domain::agents_api::ToolCatalog;
    let tools = vec![ArtifactToolInfo {
        name: CREATE_ARTIFACT_TOOL.to_owned(),
        description: "Create".to_owned(),
        input_schema: json!({"type": "object"}),
    }];
    let completed = with_tools(Response::Tools(ToolCatalog::default()), tools.clone());
    assert!(matches!(completed, Response::Tools(catalog) if catalog.artifact_tools == tools));
    assert_eq!(with_tools(Response::Noted, tools), Response::Noted);
}
