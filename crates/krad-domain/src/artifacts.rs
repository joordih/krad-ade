use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

mod saved;

pub use saved::{ArtifactTool, SavedArtifact};

pub const MAX_ARTIFACT_BYTES: usize = 1024 * 1024;
pub const MAX_ARTIFACT_FILES: usize = 64;
pub const MAX_ARTIFACT_TITLE_CHARS: usize = 80;
pub const ARTIFACT_ENTRY: &str = "index.html";
const MAX_PATH_CHARS: usize = 120;
const PATH_PUNCTUATION: [char; 3] = ['-', '_', '.'];
const SEPARATOR: char = '/';
const HIDDEN_MARK: char = '.';

#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default, Serialize, Deserialize,
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct ArtifactId(pub u64);

impl ArtifactId {
    pub const FIRST: Self = Self(1);

    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

impl fmt::Display for ArtifactId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct ArtifactVersion(pub u32);

impl ArtifactVersion {
    pub const FIRST: Self = Self(1);

    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

impl fmt::Display for ArtifactVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InvalidArtifact {
    Path,
    Title,
    NoEntry,
    TooManyFiles,
    TooLarge,
    Notice,
}

impl fmt::Display for InvalidArtifact {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Path => formatter.write_str(
                "an artifact file needs a relative path of letters, digits, '-', '_' and '.', such as js/chart.js",
            ),
            Self::Title => write!(
                formatter,
                "an artifact needs a title of at most {MAX_ARTIFACT_TITLE_CHARS} characters"
            ),
            Self::NoEntry => write!(formatter, "an artifact needs a file named {ARTIFACT_ENTRY}"),
            Self::TooManyFiles => {
                write!(formatter, "an artifact holds at most {MAX_ARTIFACT_FILES} files")
            }
            Self::TooLarge => write!(
                formatter,
                "an artifact holds at most {MAX_ARTIFACT_BYTES} bytes in all"
            ),
            Self::Notice => formatter.write_str("this text does not tell of a saved artifact"),
        }
    }
}

impl std::error::Error for InvalidArtifact {}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(as = "String"))]
#[serde(try_from = "String", into = "String")]
pub struct ArtifactPath(String);

impl ArtifactPath {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_plain_segment(segment: &str) -> bool {
    !segment.is_empty()
        && !segment.starts_with(HIDDEN_MARK)
        && segment
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || PATH_PUNCTUATION.contains(&ch))
}

impl TryFrom<String> for ArtifactPath {
    type Error = InvalidArtifact;

    fn try_from(raw: String) -> Result<Self, Self::Error> {
        let valid = raw.len() <= MAX_PATH_CHARS && raw.split(SEPARATOR).all(is_plain_segment);
        valid.then_some(Self(raw)).ok_or(InvalidArtifact::Path)
    }
}

impl std::str::FromStr for ArtifactPath {
    type Err = InvalidArtifact;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        Self::try_from(raw.to_owned())
    }
}

impl From<ArtifactPath> for String {
    fn from(path: ArtifactPath) -> Self {
        path.0
    }
}

impl fmt::Display for ArtifactPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(as = "String"))]
#[serde(try_from = "String", into = "String")]
pub struct ArtifactTitle(String);

impl ArtifactTitle {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ArtifactTitle {
    type Error = InvalidArtifact;

    fn try_from(raw: String) -> Result<Self, Self::Error> {
        let title = raw.trim();
        let valid = !title.is_empty()
            && title.chars().count() <= MAX_ARTIFACT_TITLE_CHARS
            && !title.chars().any(char::is_control);
        valid
            .then(|| Self(title.to_owned()))
            .ok_or(InvalidArtifact::Title)
    }
}

impl std::str::FromStr for ArtifactTitle {
    type Err = InvalidArtifact;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        Self::try_from(raw.to_owned())
    }
}

impl From<ArtifactTitle> for String {
    fn from(title: ArtifactTitle) -> Self {
        title.0
    }
}

impl fmt::Display for ArtifactTitle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

pub type ArtifactFileMap = BTreeMap<ArtifactPath, String>;

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(as = "BTreeMap<String, String>"))]
#[serde(try_from = "ArtifactFileMap", into = "ArtifactFileMap")]
pub struct ArtifactFiles(ArtifactFileMap);

impl ArtifactFiles {
    #[must_use]
    pub fn get(&self, path: &ArtifactPath) -> Option<&str> {
        self.0.get(path).map(String::as_str)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&ArtifactPath, &str)> {
        self.0.iter().map(|(path, text)| (path, text.as_str()))
    }

    /// # Errors
    ///
    /// Fails when the changed files are no longer a valid artifact.
    pub fn changed(
        mut self,
        written: ArtifactFileMap,
        removed: &[ArtifactPath],
    ) -> Result<Self, InvalidArtifact> {
        self.0.retain(|path, _| !removed.contains(path));
        self.0.extend(written);
        Self::try_from(self.0)
    }
}

impl TryFrom<ArtifactFileMap> for ArtifactFiles {
    type Error = InvalidArtifact;

    fn try_from(files: ArtifactFileMap) -> Result<Self, Self::Error> {
        if !files.keys().any(|path| path.as_str() == ARTIFACT_ENTRY) {
            return Err(InvalidArtifact::NoEntry);
        }
        if files.len() > MAX_ARTIFACT_FILES {
            return Err(InvalidArtifact::TooManyFiles);
        }
        if files.values().map(String::len).sum::<usize>() > MAX_ARTIFACT_BYTES {
            return Err(InvalidArtifact::TooLarge);
        }
        Ok(Self(files))
    }
}

impl From<ArtifactFiles> for ArtifactFileMap {
    fn from(files: ArtifactFiles) -> Self {
        files.0
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ArtifactInfo {
    pub id: ArtifactId,
    pub title: ArtifactTitle,
    pub latest: ArtifactVersion,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ArtifactContent {
    pub info: ArtifactInfo,
    pub version: ArtifactVersion,
    pub files: ArtifactFiles,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ArtifactChange {
    pub artifact: ArtifactId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<ArtifactTitle>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "BTreeMap<String, String>"))]
    pub files: ArtifactFileMap,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remove: Vec<ArtifactPath>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(entries: &[(&str, &str)]) -> Result<ArtifactFileMap, InvalidArtifact> {
        entries
            .iter()
            .map(|(path, text)| Ok((path.parse()?, (*text).to_owned())))
            .collect()
    }

    #[test]
    fn a_path_stays_inside_its_artifact() {
        for good in ["index.html", "js/chart.v2.js", "a_b/c-d.css"] {
            assert!(good.parse::<ArtifactPath>().is_ok(), "{good}");
        }
        for bad in [
            "",
            "/index.html",
            "../x",
            "a/../b",
            "a//b",
            "a/",
            ".env",
            "a\\b",
            "c:x",
            "a b",
            "a?b",
            "a%2e",
            "ñ.js",
        ] {
            assert_eq!(
                bad.parse::<ArtifactPath>(),
                Err(InvalidArtifact::Path),
                "{bad}"
            );
        }
        assert!("a"
            .repeat(MAX_PATH_CHARS + 1)
            .parse::<ArtifactPath>()
            .is_err());
    }

    #[test]
    fn a_title_is_trimmed_and_never_blank() {
        assert_eq!(
            " Sales ".parse::<ArtifactTitle>().map(String::from),
            Ok("Sales".to_owned())
        );
        assert!("  ".parse::<ArtifactTitle>().is_err());
        assert!("a\nb".parse::<ArtifactTitle>().is_err());
        assert!("ñ"
            .repeat(MAX_ARTIFACT_TITLE_CHARS)
            .parse::<ArtifactTitle>()
            .is_ok());
    }

    #[test]
    fn files_need_an_entry_and_stay_within_the_limits() -> Result<(), InvalidArtifact> {
        assert_eq!(
            ArtifactFiles::try_from(files(&[("main.js", "")])?),
            Err(InvalidArtifact::NoEntry)
        );
        let large = "x".repeat(MAX_ARTIFACT_BYTES);
        assert!(ArtifactFiles::try_from(files(&[(ARTIFACT_ENTRY, &large)])?).is_ok());
        assert_eq!(
            ArtifactFiles::try_from(files(&[(ARTIFACT_ENTRY, &large), ("a.js", "x")])?),
            Err(InvalidArtifact::TooLarge)
        );
        let mut many = files(&[(ARTIFACT_ENTRY, "")])?;
        for number in 0..MAX_ARTIFACT_FILES {
            many.insert(format!("{number}.js").parse()?, String::new());
        }
        assert_eq!(
            ArtifactFiles::try_from(many),
            Err(InvalidArtifact::TooManyFiles)
        );
        Ok(())
    }

    #[test]
    fn a_change_replaces_adds_and_removes_files() -> Result<(), InvalidArtifact> {
        let first = ArtifactFiles::try_from(files(&[(ARTIFACT_ENTRY, "1"), ("old.js", "o")])?)?;
        let changed = first.clone().changed(
            files(&[(ARTIFACT_ENTRY, "2"), ("new.js", "n")])?,
            &["old.js".parse()?],
        )?;
        let expected = files(&[(ARTIFACT_ENTRY, "2"), ("new.js", "n")])?;
        assert_eq!(ArtifactFileMap::from(changed), expected);
        assert_eq!(
            first.changed(ArtifactFileMap::new(), &[ARTIFACT_ENTRY.parse()?]),
            Err(InvalidArtifact::NoEntry)
        );
        Ok(())
    }

    #[test]
    fn wrong_files_are_refused_when_read() {
        let read = serde_json::from_str::<ArtifactFiles>;
        assert!(read(r#"{"index.html":"hi"}"#).is_ok());
        assert!(read(r#"{"index.html":"hi","../x":"no"}"#).is_err());
        assert!(read(r#"{"main.js":"hi"}"#).is_err());
    }
}
