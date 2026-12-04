use crate::config_dir::config_dir;
use krad_domain::UserKeymap;
use std::path::PathBuf;

const KEYMAP_FILE_NAME: &str = "keymap.json";

#[derive(Debug, thiserror::Error)]
pub enum KeymapReadError {
    #[error("keymap.json could not be read: {0}")]
    Unreadable(#[from] std::io::Error),
    #[error("keymap.json is not a keymap: {0}")]
    Malformed(#[from] serde_json::Error),
}

#[must_use]
pub fn keymap_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(KEYMAP_FILE_NAME))
}

/// # Errors
///
/// Fails when `keymap.json` exists but cannot be read or is not a keymap; a missing file is an
/// empty keymap.
pub fn read_keymap() -> Result<UserKeymap, KeymapReadError> {
    let Some(path) = keymap_path() else {
        return Ok(UserKeymap::default());
    };
    match std::fs::read(&path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(UserKeymap::default()),
        Err(error) => Err(error.into()),
    }
}
