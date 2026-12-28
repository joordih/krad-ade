use super::*;
use std::collections::HashSet;

#[test]
fn every_request_has_one_entry_whose_example_is_its_own_kind() -> Result<(), serde_json::Error> {
    let catalog = api_catalog(None);
    let names: HashSet<&str> = catalog
        .requests
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(names.len(), catalog.requests.len());
    for entry in &catalog.requests {
        assert_eq!(entry.example.name(), entry.name);
        assert_ne!(entry.summary, "");
        let line = serde_json::to_string(&entry.example)?;
        assert_eq!(serde_json::from_str::<Request>(&line)?, entry.example);
    }
    Ok(())
}

#[test]
fn the_catalog_names_who_may_call_and_how_long_it_waits() {
    let entry = |name| api_catalog(Some(name)).requests.into_iter().next();
    let spawn = entry("spawn");
    assert_eq!(
        spawn.as_ref().map(|entry| entry.callers),
        Some(Callers::Leads)
    );
    assert_eq!(spawn.as_ref().map(|entry| entry.lead_only), Some(true));
    assert_eq!(spawn.map(|entry| entry.deadline_secs), Some(60));
    assert_eq!(
        entry("List").map(|entry| entry.callers),
        Some(Callers::Everyone)
    );
    assert_eq!(
        entry("Check").map(|entry| entry.stability),
        Some(Stability::Deprecated)
    );
    assert_eq!(
        entry("Hook").map(|entry| entry.stability),
        Some(Stability::Integration)
    );
    assert_eq!(
        entry("Askpass").map(|entry| entry.callers),
        Some(Callers::AppGit)
    );
    assert_eq!(
        entry("Describe").map(|entry| entry.since),
        Some(DESCRIBE_SINCE)
    );
    for name in ["CreateArtifact", "UpdateArtifact", "ReadArtifact"] {
        assert_eq!(entry(name).map(|entry| entry.since), Some(ARTIFACTS_SINCE));
    }
    assert!(entry("Nothing").is_none());
}

#[test]
fn the_catalog_carries_the_revision_it_describes() {
    let catalog = api_catalog(None);
    assert_eq!(catalog.revision, API_REVISION);
    assert!(DESCRIBE_SINCE <= API_REVISION);
    assert!(catalog
        .requests
        .iter()
        .all(|entry| entry.since <= API_REVISION));
}
