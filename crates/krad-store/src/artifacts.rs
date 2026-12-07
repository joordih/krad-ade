use a2ui_llm::{ArtifactStore, ArtifactVersion, StoreError};
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use crate::config_dir::config_dir;

const ARTIFACTS_DIR_NAME: &str = "artifacts";
const ID_PREFIX: &str = "art_";
const VERSION_PREFIX: &str = "v";
const VERSION_SUFFIX: &str = ".json";
const FIRST_ARTIFACT_NUMBER: u64 = 1;
const ID_ATTEMPTS: u64 = 64;
const NOT_AN_ARTIFACT: &str = "not an artifact id";
const NO_FREE_ID: &str = "no free artifact id";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactFiles {
    root: PathBuf,
}

fn unavailable(error: &impl ToString) -> StoreError {
    StoreError::Unavailable(error.to_string())
}

fn canonical_number(text: &str) -> Option<u64> {
    let number = text.parse::<u64>().ok()?;
    (number.to_string() == text).then_some(number)
}

fn artifact_number(id: &str) -> Option<u64> {
    canonical_number(id.strip_prefix(ID_PREFIX)?)
}

fn version_number(file_name: &str) -> Option<u64> {
    canonical_number(
        file_name
            .strip_prefix(VERSION_PREFIX)?
            .strip_suffix(VERSION_SUFFIX)?,
    )
}

fn version_file(folder: &Path, version: u64) -> PathBuf {
    folder.join(format!("{VERSION_PREFIX}{version}{VERSION_SUFFIX}"))
}

fn names_in(folder: &Path) -> Result<Vec<String>, StoreError> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(unavailable(&error)),
    };
    entries
        .map(|entry| {
            entry
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .map_err(|error| unavailable(&error))
        })
        .collect()
}

fn version_numbers(folder: &Path) -> Result<Vec<u64>, StoreError> {
    let mut numbers: Vec<u64> = names_in(folder)?
        .iter()
        .filter_map(|name| version_number(name))
        .collect();
    numbers.sort_unstable();
    Ok(numbers)
}

fn read_version(folder: &Path, version: u64) -> Result<Option<ArtifactVersion>, StoreError> {
    let bytes = match fs::read(version_file(folder, version)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(unavailable(&error)),
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|error| unavailable(&error))
}

impl ArtifactFiles {
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.join(ARTIFACTS_DIR_NAME),
        }
    }

    #[must_use]
    pub fn in_config_folder() -> Option<Self> {
        config_dir().map(|dir| Self::new(&dir))
    }

    fn folder(&self, artifact_id: &str) -> Option<PathBuf> {
        artifact_number(artifact_id).map(|_| self.root.join(artifact_id))
    }

    fn artifact_numbers(&self) -> Result<Vec<u64>, StoreError> {
        let mut numbers: Vec<u64> = names_in(&self.root)?
            .iter()
            .filter_map(|name| artifact_number(name))
            .collect();
        numbers.sort_unstable();
        Ok(numbers)
    }
}

impl ArtifactStore for ArtifactFiles {
    fn next_artifact_id(&self) -> Result<String, StoreError> {
        fs::create_dir_all(&self.root).map_err(|error| unavailable(&error))?;
        let first = self
            .artifact_numbers()?
            .last()
            .map_or(FIRST_ARTIFACT_NUMBER, |last| last + 1);
        for number in first..first + ID_ATTEMPTS {
            let id = format!("{ID_PREFIX}{number}");
            match fs::create_dir(self.root.join(&id)) {
                Ok(()) => return Ok(id),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(unavailable(&error)),
            }
        }
        Err(unavailable(&NO_FREE_ID))
    }

    fn get_latest(&self, artifact_id: &str) -> Result<Option<ArtifactVersion>, StoreError> {
        let Some(folder) = self.folder(artifact_id) else {
            return Ok(None);
        };
        match version_numbers(&folder)?.last() {
            Some(latest) => read_version(&folder, *latest),
            None => Ok(None),
        }
    }

    fn get_version(
        &self,
        artifact_id: &str,
        version: u64,
    ) -> Result<Option<ArtifactVersion>, StoreError> {
        match self.folder(artifact_id) {
            Some(folder) => read_version(&folder, version),
            None => Ok(None),
        }
    }

    fn list_versions(&self, artifact_id: &str) -> Result<Vec<ArtifactVersion>, StoreError> {
        let Some(folder) = self.folder(artifact_id) else {
            return Ok(Vec::new());
        };
        let mut versions = Vec::new();
        for number in version_numbers(&folder)? {
            versions.extend(read_version(&folder, number)?);
        }
        Ok(versions)
    }

    fn list_artifact_ids(&self) -> Result<Vec<String>, StoreError> {
        Ok(self
            .artifact_numbers()?
            .into_iter()
            .map(|number| format!("{ID_PREFIX}{number}"))
            .collect())
    }

    fn put_version(&self, entry: ArtifactVersion) -> Result<(), StoreError> {
        let folder = self
            .folder(&entry.artifact_id)
            .ok_or_else(|| unavailable(&NOT_AN_ARTIFACT))?;
        let conflict = |latest: u64| StoreError::VersionConflict {
            artifact_id: entry.artifact_id.clone(),
            latest,
        };
        let latest = version_numbers(&folder)?.last().copied();
        if let Some(latest) = latest.filter(|latest| entry.version <= *latest) {
            return Err(conflict(latest));
        }
        fs::create_dir_all(&folder).map_err(|error| unavailable(&error))?;
        let bytes = serde_json::to_vec(&entry).map_err(|error| unavailable(&error))?;
        let mut file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(version_file(&folder, entry.version))
        {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                return Err(conflict(entry.version));
            }
            Err(error) => return Err(unavailable(&error)),
        };
        file.write_all(&bytes).map_err(|error| unavailable(&error))
    }
}

#[cfg(test)]
mod tests;
