use super::request::{parse_value, CliError, Options};
use super::verb::ArtifactAction;
use crate::protocol::Request;
use krad_domain::{
    ArtifactChange, ArtifactContent, ArtifactFileMap, ArtifactFiles, ArtifactId, ArtifactInfo,
    ArtifactPath, ArtifactVersion, InvalidArtifact, SavedArtifact, ARTIFACT_ENTRY,
    MAX_ARTIFACT_BYTES, MAX_ARTIFACT_FILES,
};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const FLAG_REMOVE: &str = "--remove";
const FLAG_VERSION: &str = "--version";
const FLAG_TITLE: &str = "--title";
pub(super) const ARTIFACT_FLAGS: [&str; 3] = [FLAG_TITLE, FLAG_REMOVE, FLAG_VERSION];
const STANDARD_INPUT: &str = "-";
const HIDDEN_MARK: char = '.';
const PATH_SEPARATOR: char = '/';
const ARTIFACT_NUMBER: &str = "artifact number";
const TITLE: &str = "artifact title";
const VERSION_NUMBER: &str = "artifact version";

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(super) enum SourceError {
    #[error("could not read {path}: {reason}")]
    Unreadable { path: String, reason: String },
    #[error("{0} is neither a file nor a folder")]
    NotAFile(String),
    #[error("{path}: {reason}")]
    Refused {
        path: String,
        reason: InvalidArtifact,
    },
}

fn unreadable(path: &Path, error: &io::Error) -> SourceError {
    SourceError::Unreadable {
        path: path.display().to_string(),
        reason: error.to_string(),
    }
}

struct Source {
    files: ArtifactFileMap,
    bytes_left: usize,
}

impl Source {
    fn new() -> Self {
        Self {
            files: ArtifactFileMap::new(),
            bytes_left: MAX_ARTIFACT_BYTES,
        }
    }

    fn take(
        &mut self,
        from: &Path,
        input: impl Read,
        path: ArtifactPath,
    ) -> Result<(), SourceError> {
        let refused = |reason| SourceError::Refused {
            path: from.display().to_string(),
            reason,
        };
        if self.files.len() == MAX_ARTIFACT_FILES {
            return Err(refused(InvalidArtifact::TooManyFiles));
        }
        let most = u64::try_from(self.bytes_left)
            .unwrap_or(u64::MAX)
            .saturating_add(1);
        let mut bytes = Vec::new();
        input
            .take(most)
            .read_to_end(&mut bytes)
            .map_err(|error| unreadable(from, &error))?;
        self.bytes_left = self
            .bytes_left
            .checked_sub(bytes.len())
            .ok_or_else(|| refused(InvalidArtifact::TooLarge))?;
        let text = String::from_utf8(bytes)
            .map_err(|error| unreadable(from, &io::Error::other(error.utf8_error())))?;
        self.files.insert(path, text);
        Ok(())
    }

    fn open(&mut self, from: &Path, path: ArtifactPath) -> Result<(), SourceError> {
        let file = File::open(from).map_err(|error| unreadable(from, &error))?;
        self.take(from, file, path)
    }

    fn walk(&mut self, root: PathBuf) -> Result<(), SourceError> {
        let mut folders = vec![(root, String::new())];
        while let Some((folder, prefix)) = folders.pop() {
            let entries = fs::read_dir(&folder).map_err(|error| unreadable(&folder, &error))?;
            for entry in entries {
                let entry = entry.map_err(|error| unreadable(&folder, &error))?;
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with(HIDDEN_MARK) {
                    continue;
                }
                let from = entry.path();
                let kind = entry
                    .file_type()
                    .map_err(|error| unreadable(&from, &error))?;
                let relative = format!("{prefix}{name}");
                if kind.is_dir() {
                    folders.push((from, format!("{relative}{PATH_SEPARATOR}")));
                } else if kind.is_file() {
                    let path = relative.parse().map_err(|reason| SourceError::Refused {
                        path: from.display().to_string(),
                        reason,
                    })?;
                    self.open(&from, path)?;
                } else {
                    return Err(SourceError::NotAFile(from.display().to_string()));
                }
            }
        }
        Ok(())
    }
}

fn source_files(source: &str) -> Result<ArtifactFileMap, SourceError> {
    let path = Path::new(source);
    let entry = || {
        ARTIFACT_ENTRY
            .parse()
            .map_err(|reason| SourceError::Refused {
                path: source.to_owned(),
                reason,
            })
    };
    let mut found = Source::new();
    if source == STANDARD_INPUT {
        found.take(path, io::stdin().lock(), entry()?)?;
        return Ok(found.files);
    }
    let kind = fs::metadata(path).map_err(|error| unreadable(path, &error))?;
    if kind.is_dir() {
        found.walk(path.to_path_buf())?;
    } else if kind.is_file() {
        found.open(path, entry()?)?;
    } else {
        return Err(SourceError::NotAFile(source.to_owned()));
    }
    Ok(found.files)
}

#[derive(Default)]
struct Given {
    words: Vec<String>,
    remove: Vec<ArtifactPath>,
    version: Option<ArtifactVersion>,
}

impl Given {
    fn read(words: &[String]) -> Result<Self, CliError> {
        let mut given = Self::default();
        let mut words = words.iter();
        while let Some(word) = words.next() {
            let mut value = || {
                words
                    .next()
                    .ok_or_else(|| CliError::FlagNeedsValue(word.clone()))
            };
            match word.as_str() {
                FLAG_REMOVE => given.remove.push(parse_value(FLAG_REMOVE, value()?)?),
                FLAG_VERSION => {
                    given.version = Some(ArtifactVersion(parse_value(VERSION_NUMBER, value()?)?));
                }
                _ => given.words.push(word.clone()),
            }
        }
        Ok(given)
    }
}

fn artifact_id(text: &str) -> Result<ArtifactId, CliError> {
    parse_value(ARTIFACT_NUMBER, text).map(ArtifactId)
}

pub(super) fn artifact_request(options: &Options) -> Result<Request, CliError> {
    let (action, rest) = options
        .positional
        .split_first()
        .ok_or(CliError::ArtifactNeedsAction)?;
    let action: ArtifactAction = action.parse()?;
    let given = Given::read(rest)?;
    match (action, given.words.as_slice()) {
        (ArtifactAction::Create, [title, source]) => Ok(Request::CreateArtifact {
            title: parse_value(TITLE, title)?,
            files: ArtifactFiles::try_from(source_files(source)?).map_err(|reason| {
                SourceError::Refused {
                    path: source.clone(),
                    reason,
                }
            })?,
        }),
        (ArtifactAction::Update, [id, source @ ..]) if source.len() <= 1 => {
            Ok(Request::UpdateArtifact(ArtifactChange {
                artifact: artifact_id(id)?,
                title: options
                    .title
                    .as_deref()
                    .map(|title| parse_value(TITLE, title))
                    .transpose()?,
                files: source
                    .first()
                    .map(|source| source_files(source))
                    .transpose()?
                    .unwrap_or_default(),
                remove: given.remove,
            }))
        }
        (ArtifactAction::Read, [id]) => Ok(Request::ReadArtifact {
            artifact: artifact_id(id)?,
            version: given.version,
        }),
        _ => Err(CliError::ArtifactNeedsAction),
    }
}

pub(crate) fn render_saved(info: &ArtifactInfo) -> String {
    SavedArtifact(info.clone()).to_string()
}

pub(crate) fn render_artifact(content: &ArtifactContent) -> String {
    let heading = format!(
        "Artifact {} \"{}\", version {} of {}",
        content.info.id, content.info.title, content.version, content.info.latest
    );
    content.files.iter().fold(heading, |text, (path, file)| {
        format!("{text}\n\n--- {path} ---\n{file}")
    })
}

#[cfg(test)]
mod tests;
