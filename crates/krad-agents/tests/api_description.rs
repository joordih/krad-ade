use krad_agents::{
    api_catalog, check_answer, ApiDiscovery, ApiRevision, Envelope, ErrorCode, Request, Response,
    StateReason, TerminalState, API_MIN_REVISION, API_REVISION, API_VERSION, MAILBOX_REMOVED_IN,
};
use krad_domain::AgentState;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::path::PathBuf;

const DESCRIPTION: &str = include_str!("../../../sdk/schema/krad-agents-api.json");
const LOCK_FILE: &str = "../../sdk/schema/krad-agents-api.lock";
const CATALOG_FILE: &str = "../../sdk/schema/krad-agents-api.catalog.json";
const WRITE_VAR: &str = "KRAD_AGENTS_API_LOCK";
const WRITE_VALUE: &str = "write";

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn description() -> serde_json::Result<Value> {
    serde_json::from_str(DESCRIPTION)
}

fn exact<T: DeserializeOwned + Serialize>(example: &Value) -> TestResult {
    let parsed: T = serde_json::from_value(example.clone())?;
    let written = serde_json::to_value(&parsed)?;
    assert_eq!(
        &written, example,
        "the description must match the wire exactly"
    );
    Ok(())
}

fn entries(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_object().into_iter().flat_map(|map| map.values())
}

fn names(value: &Value) -> Vec<&str> {
    value.as_array().map_or_else(Vec::new, |items| {
        items.iter().filter_map(Value::as_str).collect()
    })
}

#[test]
fn every_example_line_reads_and_writes_back_as_itself() -> TestResult {
    let api = description()?;
    assert_eq!(api["api_version"], API_VERSION.0);
    exact::<ApiDiscovery>(&api["discovery"]["example"])?;
    for request in entries(&api["requests"]) {
        let envelope: Envelope = serde_json::from_value(request.clone())?;
        assert_eq!(envelope.api_version, API_VERSION);
    }
    for response in entries(&api["responses"]) {
        exact::<Response>(response)?;
    }
    let session = api["example_session"].as_array().ok_or("a session")?;
    assert!(session.len() > 2);
    for step in session {
        match step["from"].as_str() {
            Some("client") => {
                serde_json::from_value::<Envelope>(step["line"].clone())?;
            }
            Some("app") => exact::<Response>(&step["line"])?,
            other => return Err(format!("unknown side {other:?}").into()),
        }
    }
    Ok(())
}

#[test]
fn the_listed_codes_states_and_reasons_are_the_ones_the_api_speaks() -> TestResult {
    let api = description()?;
    let codes: Vec<&str> = ErrorCode::ALL.iter().map(|code| code.name()).collect();
    assert_eq!(names(&api["error_codes"]), codes);
    let reasons: Vec<&str> = StateReason::ALL
        .iter()
        .map(|reason| reason.name())
        .collect();
    assert_eq!(names(&api["reasons"]), reasons);
    let states: Vec<String> = AgentState::ALL
        .into_iter()
        .map(TerminalState::Running)
        .chain([TerminalState::Exited, TerminalState::Closed])
        .map(|state| state.to_string())
        .collect();
    let mut listed: Vec<&str> = names(&api["states"]);
    listed.sort_unstable();
    let mut spoken: Vec<&str> = states.iter().map(String::as_str).collect();
    spoken.sort_unstable();
    assert_eq!(listed, spoken);
    for reason in StateReason::ALL {
        assert_eq!(serde_json::to_value(reason)?, reason.name());
    }
    Ok(())
}

#[test]
fn the_deprecated_mailbox_is_described_with_the_answer_old_clients_still_get() -> TestResult {
    let api = description()?;
    let deprecated = &api["deprecated"];
    assert_eq!(deprecated["removed_in_api_version"], MAILBOX_REMOVED_IN.0);
    assert!(MAILBOX_REMOVED_IN > API_VERSION);
    assert_eq!(
        serde_json::from_value::<Response>(api["responses"]["check_deprecated"].clone())?,
        check_answer()
    );
    let check: Envelope = serde_json::from_value(api["requests"]["check"].clone())?;
    assert!(matches!(check.request, Request::Check { .. }));
    let send: Envelope = serde_json::from_value(api["requests"]["send"].clone())?;
    assert!(matches!(send.request, Request::Send { .. }));
    for name in ["Check", "Send"] {
        assert!(deprecated["requests"][name].is_string(), "{name}");
    }
    for name in ["Messages", "Sent"] {
        assert!(deprecated["responses"][name].is_string(), "{name}");
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct DescriptionLock {
    revision: ApiRevision,
    sha256: String,
}

fn lock_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(LOCK_FILE)
}

fn sha256_hex(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").unwrap_or_default();
            hex
        })
}

fn catalog_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(CATALOG_FILE)
}

fn generated_catalog() -> serde_json::Result<String> {
    Ok(format!(
        "{}\n",
        serde_json::to_string_pretty(&api_catalog(None))?
    ))
}

#[test]
fn the_published_catalog_is_the_generated_one() -> TestResult {
    let generated = generated_catalog()?;
    if std::env::var(WRITE_VAR).as_deref() == Ok(WRITE_VALUE) {
        std::fs::write(catalog_path(), &generated)?;
    }
    assert!(
        std::fs::read_to_string(catalog_path()).ok() == Some(generated),
        "the catalog is stale: run `{WRITE_VAR}={WRITE_VALUE} cargo test -p krad-agents --test api_description`"
    );
    Ok(())
}

#[test]
fn the_description_names_the_revision_the_app_serves() -> TestResult {
    let api = description()?;
    assert_eq!(api["revision"], API_REVISION.0);
    assert_eq!(api["min_revision"], API_MIN_REVISION.0);
    Ok(())
}

#[test]
fn a_changed_description_carries_a_new_revision() -> TestResult {
    let current = DescriptionLock {
        revision: API_REVISION,
        sha256: sha256_hex(&format!("{DESCRIPTION}{}", generated_catalog()?)),
    };
    let locked: Option<DescriptionLock> = std::fs::read_to_string(lock_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok());
    if locked.as_ref() == Some(&current) {
        return Ok(());
    }
    let same_revision = locked
        .as_ref()
        .is_some_and(|locked| locked.revision >= current.revision);
    assert!(
        !same_revision,
        "the agents API description changed: raise API_REVISION, then run `{WRITE_VAR}={WRITE_VALUE} cargo test -p krad-agents --test api_description`"
    );
    if std::env::var(WRITE_VAR).as_deref() == Ok(WRITE_VALUE) {
        let pretty = format!("{}\n", serde_json::to_string_pretty(&current)?);
        std::fs::write(lock_path(), pretty)?;
        return Ok(());
    }
    Err(format!(
        "the revision lock is stale: run `{WRITE_VAR}={WRITE_VALUE} cargo test -p krad-agents --test api_description`"
    )
    .into())
}
