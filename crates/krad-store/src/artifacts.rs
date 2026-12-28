use krad_domain::{
    ArtifactChange, ArtifactContent, ArtifactFiles, ArtifactId, ArtifactInfo, ArtifactTitle,
    ArtifactVersion, EnvironmentName, InvalidArtifact, TerminalId,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::hash::{BuildHasher as _, RandomState};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use crate::chat_images::environment_folder;

const ARTIFACTS_DIR_NAME: &str = "artifacts";
const VERSION_EXTENSION: &str = "json";
const DRAFT_EXTENSION: &str = "draft";
const SAVE_ATTEMPTS: usize = 64;

#[derive(Debug, thiserror::Error)]
pub enum ArtifactError {
    #[error("This chat has no artifact {0}")]
    NoArtifact(ArtifactId),
    #[error("Artifact {artifact} has no version {version}")]
    NoVersion {
        artifact: ArtifactId,
        version: ArtifactVersion,
    },
    #[error("{0}")]
    Invalid(#[from] InvalidArtifact),
    #[error("Could not save the artifact: {0}")]
    Save(io::Error),
    #[error("Could not read the artifact: {0}")]
    Read(io::Error),
    #[error("Could not delete the chat's artifacts: {0}")]
    Delete(io::Error),
}

#[derive(Serialize, Deserialize)]
struct StoredVersion {
    title: ArtifactTitle,
    files: ArtifactFiles,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artifacts {
    root: PathBuf,
}

impl Artifacts {
    #[must_use]
    pub const fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn chat_folder(&self, env: &EnvironmentName, chat: TerminalId) -> PathBuf {
        self.root
            .join(ARTIFACTS_DIR_NAME)
            .join(environment_folder(env))
            .join(chat.as_u64().to_string())
    }

    fn folder(&self, env: &EnvironmentName, chat: TerminalId, artifact: ArtifactId) -> PathBuf {
        self.chat_folder(env, chat).join(artifact.to_string())
    }

    /// # Errors
    ///
    /// Fails when the artifact cannot be written.
    pub fn create(
        &self,
        env: &EnvironmentName,
        chat: TerminalId,
        title: ArtifactTitle,
        files: ArtifactFiles,
    ) -> Result<ArtifactInfo, ArtifactError> {
        let chat_folder = self.chat_folder(env, chat);
        fs::create_dir_all(&chat_folder).map_err(ArtifactError::Save)?;
        let id = claim_folder(&chat_folder).map_err(ArtifactError::Save)?;
        let stored = StoredVersion { title, files };
        publish(
            &chat_folder.join(id.to_string()),
            ArtifactVersion::FIRST,
            &stored,
        )
        .map_err(ArtifactError::Save)?;
        Ok(ArtifactInfo {
            id,
            title: stored.title,
            latest: ArtifactVersion::FIRST,
        })
    }

    /// # Errors
    ///
    /// Fails when the chat has no such artifact, the changed files are not a valid artifact or
    /// the new version cannot be written.
    pub fn update(
        &self,
        env: &EnvironmentName,
        chat: TerminalId,
        change: &ArtifactChange,
    ) -> Result<ArtifactInfo, ArtifactError> {
        let id = change.artifact;
        let folder = self.folder(env, chat, id);
        for _ in 0..SAVE_ATTEMPTS {
            let latest = latest_version(&folder)
                .map_err(ArtifactError::Read)?
                .ok_or(ArtifactError::NoArtifact(id))?;
            let before = read_version(&folder, latest).map_err(ArtifactError::Read)?;
            let stored = StoredVersion {
                title: change.title.clone().unwrap_or(before.title),
                files: before.files.changed(change.files.clone(), &change.remove)?,
            };
            let version = latest.next();
            match publish(&folder, version, &stored) {
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(ArtifactError::Save(error)),
                Ok(()) => {
                    return Ok(ArtifactInfo {
                        id,
                        title: stored.title,
                        latest: version,
                    })
                }
            }
        }
        Err(ArtifactError::Save(ErrorKind::AlreadyExists.into()))
    }

    /// # Errors
    ///
    /// Fails when the chat has no such artifact or version, or it cannot be read.
    pub fn read(
        &self,
        env: &EnvironmentName,
        chat: TerminalId,
        artifact: ArtifactId,
        version: Option<ArtifactVersion>,
    ) -> Result<ArtifactContent, ArtifactError> {
        let folder = self.folder(env, chat, artifact);
        let latest = latest_version(&folder)
            .map_err(ArtifactError::Read)?
            .ok_or(ArtifactError::NoArtifact(artifact))?;
        let version = version.unwrap_or(latest);
        let stored = read_version(&folder, version).map_err(|error| match error.kind() {
            ErrorKind::NotFound => ArtifactError::NoVersion { artifact, version },
            _ => ArtifactError::Read(error),
        })?;
        Ok(ArtifactContent {
            info: ArtifactInfo {
                id: artifact,
                title: stored.title,
                latest,
            },
            version,
            files: stored.files,
        })
    }

    /// # Errors
    ///
    /// Fails when the chat's folder exists and cannot be read.
    pub fn list(
        &self,
        env: &EnvironmentName,
        chat: TerminalId,
    ) -> Result<Vec<ArtifactInfo>, ArtifactError> {
        let mut ids = numbered(&self.chat_folder(env, chat), |path| {
            path.file_name()?.to_str()?.parse().ok().map(ArtifactId)
        })
        .map_err(ArtifactError::Read)?;
        ids.sort_unstable();
        Ok(ids
            .into_iter()
            .filter_map(|id| match self.read(env, chat, id, None) {
                Ok(content) => Some(content.info),
                Err(_) => None,
            })
            .collect())
    }

    /// # Errors
    ///
    /// Fails when the chat's folder exists and cannot be removed.
    pub fn forget(&self, env: &EnvironmentName, chat: TerminalId) -> Result<(), ArtifactError> {
        match fs::remove_dir_all(self.chat_folder(env, chat)) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(ArtifactError::Delete(error)),
            _ => Ok(()),
        }
    }
}

fn numbered<T>(folder: &Path, number: impl Fn(&Path) -> Option<T>) -> io::Result<Vec<T>> {
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    Ok(entries
        .filter_map(|entry| number(&entry.ok()?.path()))
        .collect())
}

fn latest_version(folder: &Path) -> io::Result<Option<ArtifactVersion>> {
    let versions = numbered(folder, |path| {
        path.extension()
            .is_some_and(|extension| extension == VERSION_EXTENSION)
            .then(|| path.file_stem()?.to_str()?.parse().ok())
            .flatten()
            .map(ArtifactVersion)
    })?;
    Ok(versions.into_iter().max())
}

fn version_file(folder: &Path, version: ArtifactVersion) -> PathBuf {
    folder
        .join(version.to_string())
        .with_extension(VERSION_EXTENSION)
}

fn read_version(folder: &Path, version: ArtifactVersion) -> io::Result<StoredVersion> {
    let text = fs::read(version_file(folder, version))?;
    serde_json::from_slice(&text).map_err(io::Error::other)
}

fn claim_folder(chat_folder: &Path) -> io::Result<ArtifactId> {
    let mut id = numbered(chat_folder, |path| {
        path.file_name()?.to_str()?.parse().ok().map(ArtifactId)
    })?
    .into_iter()
    .max()
    .map_or(ArtifactId::FIRST, ArtifactId::next);
    for _ in 0..SAVE_ATTEMPTS {
        match fs::create_dir(chat_folder.join(id.to_string())) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => id = id.next(),
            Err(error) => return Err(error),
            Ok(()) => return Ok(id),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

fn publish(folder: &Path, version: ArtifactVersion, stored: &StoredVersion) -> io::Result<()> {
    let nonce = RandomState::new().hash_one(std::thread::current().id());
    let draft = folder
        .join(format!("{nonce:016x}"))
        .with_extension(DRAFT_EXTENSION);
    let published = serde_json::to_vec(stored)
        .map_err(io::Error::other)
        .and_then(|text| fs::write(&draft, text))
        .and_then(|()| fs::hard_link(&draft, version_file(folder, version)));
    drop(fs::remove_file(&draft));
    published
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::ArtifactFileMap;
    use std::collections::BTreeSet;
    use std::error::Error;

    type TestResult = Result<(), Box<dyn Error>>;

    const CHAT: TerminalId = TerminalId(4);
    const WRITERS: u32 = 8;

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

    fn main() -> EnvironmentName {
        EnvironmentName::new("main".to_owned())
    }

    fn map(entries: &[(&str, &str)]) -> Result<ArtifactFileMap, InvalidArtifact> {
        entries
            .iter()
            .map(|(path, text)| Ok((path.parse()?, (*text).to_owned())))
            .collect()
    }

    fn change(artifact: ArtifactId, files: ArtifactFileMap) -> ArtifactChange {
        ArtifactChange {
            artifact,
            title: None,
            files,
            remove: Vec::new(),
        }
    }

    #[test]
    fn every_version_of_an_artifact_stays_readable() -> TestResult {
        let scratch = Scratch::new("versions");
        let artifacts = Artifacts::new(scratch.0.clone());
        let first = map(&[("index.html", "one"), ("a.js", "a")])?;
        let created = artifacts.create(&main(), CHAT, "Sales".parse()?, first.try_into()?)?;
        assert_eq!(created.id, ArtifactId::FIRST);
        let updated = artifacts.update(
            &main(),
            CHAT,
            &change(created.id, map(&[("index.html", "two")])?),
        )?;
        assert_eq!(updated.latest, ArtifactVersion(2));
        assert_eq!(updated.title, created.title);
        let latest = artifacts.read(&main(), CHAT, created.id, None)?;
        assert_eq!(latest.files.get(&"index.html".parse()?), Some("two"));
        assert_eq!(latest.files.get(&"a.js".parse()?), Some("a"));
        let old = artifacts.read(&main(), CHAT, created.id, Some(ArtifactVersion::FIRST))?;
        assert_eq!(old.files.get(&"index.html".parse()?), Some("one"));
        assert_eq!(old.info.latest, ArtifactVersion(2));
        assert!(matches!(
            artifacts.read(&main(), CHAT, created.id, Some(ArtifactVersion(3))),
            Err(ArtifactError::NoVersion { .. })
        ));
        Ok(())
    }

    #[test]
    fn a_chat_only_reaches_and_forgets_its_own_artifacts() -> TestResult {
        let scratch = Scratch::new("owners");
        let artifacts = Artifacts::new(scratch.0.clone());
        let page = || -> Result<ArtifactFiles, InvalidArtifact> {
            map(&[("index.html", "hi")])?.try_into()
        };
        let other = TerminalId(5);
        for title in ["One", "Two"] {
            artifacts.create(&main(), CHAT, title.parse()?, page()?)?;
        }
        assert_eq!(artifacts.list(&main(), other)?.len(), 0);
        assert!(matches!(
            artifacts.read(&main(), other, ArtifactId::FIRST, None),
            Err(ArtifactError::NoArtifact(_))
        ));
        artifacts.create(&main(), other, "Theirs".parse()?, page()?)?;
        let titles: Vec<String> = artifacts
            .list(&main(), CHAT)?
            .into_iter()
            .map(|info| info.title.into())
            .collect();
        assert_eq!(titles, ["One", "Two"]);
        artifacts.forget(&main(), CHAT)?;
        artifacts.forget(&main(), CHAT)?;
        assert_eq!(artifacts.list(&main(), CHAT)?.len(), 0);
        assert_eq!(artifacts.list(&main(), other)?.len(), 1);
        Ok(())
    }

    #[test]
    fn updates_at_the_same_time_keep_each_other_s_files() -> TestResult {
        let scratch = Scratch::new("racing");
        let artifacts = Artifacts::new(scratch.0.clone());
        let page = map(&[("index.html", "hi")])?.try_into()?;
        let id = artifacts.create(&main(), CHAT, "Race".parse()?, page)?.id;
        let changes: Vec<ArtifactChange> = (0..WRITERS)
            .map(|writer| Ok(change(id, map(&[(&format!("{writer}.js"), "x")])?)))
            .collect::<Result<_, InvalidArtifact>>()?;
        let versions: BTreeSet<ArtifactVersion> = std::thread::scope(|scope| {
            let writers: Vec<_> = changes
                .iter()
                .map(|change| scope.spawn(|| artifacts.update(&main(), CHAT, change)))
                .collect();
            writers
                .into_iter()
                .filter_map(|writer| writer.join().ok()?.ok())
                .map(|info| info.latest)
                .collect()
        });
        assert_eq!(versions.len(), changes.len());
        let latest = artifacts.read(&main(), CHAT, id, None)?;
        assert_eq!(latest.files.iter().count(), changes.len() + 1);
        Ok(())
    }
}
