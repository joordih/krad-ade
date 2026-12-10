use super::*;
use a2ui_core::CreateSurfaceMessage;
use serde_json::json;

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("krad-artifacts-{name}-{}", std::process::id()));
        fs::remove_dir_all(&dir).unwrap_or_default();
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap_or_default();
    }
}

fn snapshot(surface: &str) -> serde_json::Result<CreateSurfaceMessage> {
    serde_json::from_value(json!({
        "version": "1.0",
        "createSurface": {
            "surfaceId": surface,
            "components": [{"id": "root", "component": "Text", "text": "Hello"}]
        }
    }))
}

fn version(artifact_id: &str, version: u64) -> serde_json::Result<ArtifactVersion> {
    Ok(ArtifactVersion {
        artifact_id: artifact_id.to_owned(),
        title: format!("Report v{version}"),
        description: None,
        version,
        hash: format!("hash-{version}"),
        snapshot: snapshot(artifact_id)?,
    })
}

#[test]
fn ids_count_up_across_every_artifact_and_survive_a_new_store() -> TestResult {
    let scratch = Scratch::new("ids");
    let files = ArtifactFiles::new(&scratch.0);
    assert_eq!(files.next_artifact_id()?, "art_1");
    assert_eq!(files.next_artifact_id()?, "art_2");
    let reopened = ArtifactFiles::new(&scratch.0);
    assert_eq!(reopened.next_artifact_id()?, "art_3");
    assert_eq!(
        reopened.list_artifact_ids()?,
        vec!["art_1", "art_2", "art_3"]
    );
    Ok(())
}

#[test]
fn every_version_is_kept_and_the_latest_is_the_highest() -> TestResult {
    let scratch = Scratch::new("versions");
    let files = ArtifactFiles::new(&scratch.0);
    let id = files.next_artifact_id()?;
    for number in [1, 2, 10] {
        files.put_version(version(&id, number)?)?;
    }
    assert_eq!(files.get_latest(&id)?, Some(version(&id, 10)?));
    assert_eq!(files.get_version(&id, 2)?, Some(version(&id, 2)?));
    assert_eq!(files.get_version(&id, 3)?, None);
    let listed: Vec<u64> = files
        .list_versions(&id)?
        .iter()
        .map(|entry| entry.version)
        .collect();
    assert_eq!(listed, vec![1, 2, 10]);
    Ok(())
}

#[test]
fn a_version_not_newer_than_the_latest_is_a_conflict() -> TestResult {
    let scratch = Scratch::new("conflict");
    let files = ArtifactFiles::new(&scratch.0);
    let id = files.next_artifact_id()?;
    files.put_version(version(&id, 1)?)?;
    files.put_version(version(&id, 2)?)?;
    for stale in [1, 2] {
        assert_eq!(
            files.put_version(version(&id, stale)?),
            Err(StoreError::VersionConflict {
                artifact_id: id.clone(),
                latest: 2
            })
        );
    }
    Ok(())
}

#[test]
fn an_id_that_is_not_an_artifact_never_reaches_the_disk() -> TestResult {
    let scratch = Scratch::new("outside");
    let files = ArtifactFiles::new(&scratch.0);
    for id in ["../settings", "art_01", "art_+1", "art_1/../../x", "notes"] {
        assert_eq!(files.get_latest(id)?, None);
        assert_eq!(files.list_versions(id)?, Vec::new());
        assert!(matches!(
            files.put_version(version(id, 1)?),
            Err(StoreError::Unavailable(_))
        ));
    }
    assert!(!scratch.0.join("settings").exists());
    Ok(())
}

#[test]
fn an_unknown_artifact_reads_as_nothing() -> TestResult {
    let scratch = Scratch::new("unknown");
    let files = ArtifactFiles::new(&scratch.0);
    assert_eq!(files.get_latest("art_7")?, None);
    assert_eq!(files.list_artifact_ids()?, Vec::<String>::new());
    Ok(())
}
