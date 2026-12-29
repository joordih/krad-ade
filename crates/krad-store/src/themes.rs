use crate::config_dir::config_dir;
use crate::layout::write_atomically;
use krad_domain::Theme;
use std::fs::File;
use std::io::{Error, ErrorKind, Read};
use std::path::{Path, PathBuf};

const THEMES_DIR: &str = "themes";
const THEME_EXTENSION: &str = "json";
const NO_CONFIG_DIR: &str = "no config directory";
const INCOMPLETE: &str = "a theme changed while it was read";
const LIMITS: ThemeLimits = ThemeLimits {
    files: 256,
    file_bytes: 64 * 1024,
    total_bytes: 1024 * 1024,
};

#[derive(Debug, thiserror::Error)]
pub enum UserThemesError {
    #[error("Could not read the themes: {0}")]
    Unreadable(#[from] Error),
    #[error("The themes are over the size limit")]
    OverLimit,
}

#[derive(Clone, Copy)]
struct ThemeLimits {
    files: usize,
    file_bytes: u64,
    total_bytes: u64,
}

fn themes_dir() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(THEMES_DIR))
}

fn is_theme_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == THEME_EXTENSION)
}

fn sort_by_name(themes: &mut [Theme]) {
    themes.sort_by_key(|theme| theme.name.to_lowercase());
}

fn themes_in(dir: &Path) -> Vec<Theme> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut themes: Vec<Theme> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| is_theme_file(path))
        .filter_map(|path| std::fs::read(path).ok())
        .filter_map(|bytes| serde_json::from_slice(&bytes).ok())
        .collect();
    sort_by_name(&mut themes);
    themes
}

fn is_missing(dir: &Path) -> bool {
    std::fs::symlink_metadata(dir).is_err_and(|error| error.kind() == ErrorKind::NotFound)
}

fn read_whole(source: impl Read, expected: u64, limit: u64) -> Result<Vec<u8>, UserThemesError> {
    if expected > limit {
        return Err(UserThemesError::OverLimit);
    }
    let mut bytes = Vec::new();
    let read = source
        .take(expected.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if u64::try_from(read).ok() != Some(expected) {
        return Err(Error::new(ErrorKind::UnexpectedEof, INCOMPLETE).into());
    }
    Ok(bytes)
}

fn bounded_themes_in(dir: &Path, limits: ThemeLimits) -> Result<Vec<Theme>, UserThemesError> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) if is_missing(dir) => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut themes = Vec::new();
    let mut files = 0;
    let mut remaining = limits.total_bytes;
    for entry in entries {
        let path = entry?.path();
        if !is_theme_file(&path) || !std::fs::metadata(&path)?.is_file() {
            continue;
        }
        files += 1;
        if files > limits.files {
            return Err(UserThemesError::OverLimit);
        }
        let file = File::open(&path)?;
        let expected = file.metadata()?.len();
        let bytes = read_whole(file, expected, limits.file_bytes.min(remaining))?;
        remaining = remaining.saturating_sub(expected);
        themes.extend(serde_json::from_slice::<Theme>(&bytes).ok());
    }
    sort_by_name(&mut themes);
    Ok(themes)
}

#[must_use]
pub fn read_user_themes() -> Vec<Theme> {
    themes_dir().map_or_else(Vec::new, |dir| themes_in(&dir))
}

/// # Errors
///
/// Fails when the themes folder or one of its themes cannot be read whole, or when they are over
/// the size limits. A missing folder is no themes.
pub fn read_bounded_user_themes() -> Result<Vec<Theme>, UserThemesError> {
    themes_dir().map_or_else(|| Ok(Vec::new()), |dir| bounded_themes_in(&dir, LIMITS))
}

/// # Errors
///
/// Fails when there is no config folder, or the theme cannot be written.
pub fn write_user_theme(theme: &Theme) -> std::io::Result<()> {
    let dir = themes_dir().ok_or_else(|| Error::new(ErrorKind::NotFound, NO_CONFIG_DIR))?;
    let path = dir.join(&theme.id.0).with_extension(THEME_EXTENSION);
    let bytes = serde_json::to_vec_pretty(theme)
        .map_err(|error| Error::new(ErrorKind::InvalidData, error))?;
    write_atomically(&path, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{ThemeAppearance, ThemeId};

    #[test]
    fn only_readable_json_themes_are_listed_by_name() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("krad-store-themes-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let library = include_str!("../../../assets/themes/library/dracula.json");
        let mut theme: Theme = serde_json::from_str(library)?;
        theme.id = ThemeId("mine".to_owned());
        theme.name = "Mine".to_owned();
        std::fs::write(dir.join("mine.json"), serde_json::to_vec(&theme)?)?;
        std::fs::write(dir.join("broken.json"), b"{")?;
        std::fs::write(dir.join("notes.txt"), b"hi")?;
        let themes = themes_in(&dir);
        std::fs::remove_dir_all(&dir)?;
        assert_eq!(themes.len(), 1);
        assert_eq!(themes[0].appearance, ThemeAppearance::Dark);
        Ok(())
    }

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    const SHIPPED: &str = include_str!("../../../assets/themes/library/dracula.json");

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> std::io::Result<Self> {
            let name = format!("krad-store-themes-{name}-{}", std::process::id());
            let dir = std::env::temp_dir().join(name);
            std::fs::create_dir_all(&dir)?;
            Ok(Self(dir))
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    fn shipped_bytes(copies: u64) -> u64 {
        SHIPPED.len() as u64 * copies
    }

    fn is_over_limit(result: &Result<Vec<Theme>, UserThemesError>) -> bool {
        matches!(result, Err(UserThemesError::OverLimit))
    }

    fn is_unreadable(result: &Result<Vec<Theme>, UserThemesError>) -> bool {
        matches!(result, Err(UserThemesError::Unreadable(_)))
    }

    #[test]
    fn bounded_themes_match_the_unbounded_ones_and_a_missing_folder_has_none() -> TestResult {
        let folder = Folder::new("same")?;
        std::fs::write(folder.0.join("mine.json"), SHIPPED)?;
        std::fs::write(folder.0.join("broken.json"), "{")?;
        std::fs::write(folder.0.join("notes.txt"), "hi")?;
        std::fs::create_dir(folder.0.join("folder.json"))?;
        let bounded = bounded_themes_in(&folder.0, LIMITS)?;
        assert_eq!(bounded.len(), 1);
        assert_eq!(bounded, themes_in(&folder.0));
        assert_eq!(bounded_themes_in(&folder.0.join("gone"), LIMITS)?, []);
        Ok(())
    }

    #[test]
    fn themes_are_read_up_to_each_limit_and_refused_past_it() -> TestResult {
        let folder = Folder::new("limits")?;
        std::fs::write(folder.0.join("one.json"), SHIPPED)?;
        std::fs::write(folder.0.join("two.json"), SHIPPED)?;
        let exact = ThemeLimits {
            files: 2,
            file_bytes: shipped_bytes(1),
            total_bytes: shipped_bytes(2),
        };
        assert_eq!(bounded_themes_in(&folder.0, exact)?.len(), 2);
        let past = [
            ThemeLimits { files: 1, ..exact },
            ThemeLimits {
                file_bytes: exact.file_bytes - 1,
                ..exact
            },
            ThemeLimits {
                total_bytes: exact.total_bytes - 1,
                ..exact
            },
        ];
        for limits in past {
            assert!(is_over_limit(&bounded_themes_in(&folder.0, limits)));
        }
        Ok(())
    }

    #[test]
    fn a_theme_that_is_not_read_whole_is_an_error() {
        let theme = SHIPPED.as_bytes();
        let size = shipped_bytes(1);
        assert!(read_whole(theme, size, size).is_ok_and(|bytes| bytes == theme));
        for expected in [size + 1, size - 1] {
            assert!(matches!(
                read_whole(theme, expected, size + 1),
                Err(UserThemesError::Unreadable(_))
            ));
        }
    }

    #[test]
    fn a_folder_that_cannot_be_listed_is_an_error() -> TestResult {
        let folder = Folder::new("file")?;
        let file = folder.0.join("themes");
        std::fs::write(&file, "")?;
        assert!(is_unreadable(&bounded_themes_in(&file, LIMITS)));
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_nowhere_is_an_error_as_the_folder_or_as_a_theme() -> TestResult {
        let folder = Folder::new("links")?;
        let link = folder.0.join("mine.json");
        std::os::unix::fs::symlink(folder.0.join("gone"), &link)?;
        assert!(is_unreadable(&bounded_themes_in(&link, LIMITS)));
        assert!(is_unreadable(&bounded_themes_in(&folder.0, LIMITS)));
        assert_eq!(themes_in(&folder.0), []);
        Ok(())
    }
}
