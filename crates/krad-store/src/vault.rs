use crate::config_dir::config_dir;
use keyring::{Entry, Error as KeyringError};
pub use krad_domain::LoginPlace;
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::collections::HashMap;
use std::fmt;
use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

const FALLBACK_EXTENSION: &str = "json";
const TMP_SUFFIX: &str = ".tmp";
const FILE_NAME_REPLACEMENT: char = '_';
#[cfg(unix)]
const OWNER_ONLY: u32 = 0o600;

pub(crate) struct Vault {
    pub(crate) keyring_service: &'static str,
    pub(crate) fallback_dir: &'static str,
}

type Kept = HashMap<(&'static str, String), String>;

#[derive(Clone)]
pub struct Secrets {
    backend: Backend,
    pub(crate) extensions: Option<Arc<crate::extension_secret::Installations>>,
}

#[derive(Clone)]
enum Backend {
    System,
    Memory(Arc<Mutex<Kept>>),
}

impl Secrets {
    #[must_use]
    pub const fn system() -> Self {
        Self {
            backend: Backend::System,
            extensions: None,
        }
    }

    #[must_use]
    pub fn in_memory() -> Self {
        Self {
            backend: Backend::Memory(Arc::default()),
            extensions: Some(Arc::default()),
        }
    }
}

impl fmt::Debug for Secrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let backend = match self.backend {
            Backend::System => "System",
            Backend::Memory(_) => "Memory",
        };
        f.debug_tuple("Secrets").field(&backend).finish()
    }
}

fn kept_in(kept: &Mutex<Kept>) -> std::sync::MutexGuard<'_, Kept> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, thiserror::Error)]
pub enum LoginStoreError {
    #[error("The extension was removed")]
    ExtensionRemoved,
    #[error("The system keyring failed: {0}")]
    Keyring(KeyringError),
    #[error("The saved login is unreadable; sign in again")]
    Unreadable,
    #[error("There is no system keyring and no config folder to keep the login in")]
    NoConfigDir,
    #[error("Could not keep the login in the config folder: {0}")]
    Io(#[from] std::io::Error),
}

impl From<KeyringError> for LoginStoreError {
    fn from(error: KeyringError) -> Self {
        match error {
            KeyringError::BadEncoding(_) | KeyringError::BadDataFormat(..) => Self::Unreadable,
            error => Self::Keyring(error),
        }
    }
}

pub(crate) fn find_login<T: DeserializeOwned>(
    secrets: &Secrets,
    vault: &Vault,
    host: &str,
) -> Result<Option<(T, LoginPlace)>, LoginStoreError> {
    let saved = match &secrets.backend {
        Backend::System => find_text(vault, host)?,
        Backend::Memory(kept) => kept_in(kept)
            .get(&(vault.keyring_service, host.to_owned()))
            .map(|text| (text.clone(), LoginPlace::Keyring)),
    };
    let Some((text, place)) = saved else {
        return Ok(None);
    };
    serde_json::from_str(&text)
        .map(|login| Some((login, place)))
        .map_err(|_| LoginStoreError::Unreadable)
}

fn find_text(vault: &Vault, host: &str) -> Result<Option<(String, LoginPlace)>, LoginStoreError> {
    let saved = in_keyring(vault.keyring_service, host, saved_password)?.flatten();
    let (text, place) = match saved {
        Some(text) => (text, LoginPlace::Keyring),
        None => match std::fs::read_to_string(fallback_path(vault, host)?) {
            Ok(text) => (text, LoginPlace::ConfigFolder),
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        },
    };
    Ok(Some((text, place)))
}

pub(crate) fn write_login<T: Serialize>(
    secrets: &Secrets,
    vault: &Vault,
    host: &str,
    login: &T,
) -> Result<(), LoginStoreError> {
    let text = serde_json::to_string(login).map_err(|_| LoginStoreError::Unreadable)?;
    if let Backend::Memory(kept) = &secrets.backend {
        kept_in(kept).insert((vault.keyring_service, host.to_owned()), text);
        return Ok(());
    }
    if in_keyring(vault.keyring_service, host, |entry| {
        entry.set_password(&text)
    })?
    .is_some()
    {
        return remove_fallback(vault, host);
    }
    write_owner_only(&fallback_path(vault, host)?, text.as_bytes())?;
    Ok(())
}

pub(crate) fn delete_login(
    secrets: &Secrets,
    vault: &Vault,
    host: &str,
) -> Result<(), LoginStoreError> {
    if let Backend::Memory(kept) = &secrets.backend {
        kept_in(kept).remove(&(vault.keyring_service, host.to_owned()));
        return Ok(());
    }
    in_keyring(vault.keyring_service, host, |entry| {
        match entry.delete_credential() {
            Err(KeyringError::NoEntry) => Ok(()),
            result => result,
        }
    })?;
    remove_fallback(vault, host)
}

fn saved_password(entry: &Entry) -> Result<Option<String>, KeyringError> {
    match entry.get_password() {
        Ok(text) => Ok(Some(text)),
        Err(KeyringError::NoEntry) => Ok(None),
        Err(error) => Err(error),
    }
}

fn in_keyring<T>(
    service: &str,
    host: &str,
    operation: impl FnOnce(&Entry) -> Result<T, KeyringError>,
) -> Result<Option<T>, LoginStoreError> {
    match Entry::new(service, host).and_then(|entry| operation(&entry)) {
        Ok(value) => Ok(Some(value)),
        Err(
            KeyringError::NoDefaultStore
            | KeyringError::NoStorageAccess(_)
            | KeyringError::PlatformFailure(_),
        ) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn fallback_path(vault: &Vault, host: &str) -> Result<PathBuf, LoginStoreError> {
    let dir = config_dir().ok_or(LoginStoreError::NoConfigDir)?;
    Ok(fallback_path_in(&dir, vault, host))
}

pub(crate) fn fallback_path_in(dir: &Path, vault: &Vault, host: &str) -> PathBuf {
    let name: String = host
        .chars()
        .map(|char| {
            if char.is_ascii_alphanumeric() || matches!(char, '-' | '.') {
                char
            } else {
                FILE_NAME_REPLACEMENT
            }
        })
        .collect();
    dir.join(vault.fallback_dir)
        .join(format!("{name}.{FALLBACK_EXTENSION}"))
}

fn remove_fallback(vault: &Vault, host: &str) -> Result<(), LoginStoreError> {
    let Some(dir) = config_dir() else {
        return Ok(());
    };
    match std::fs::remove_file(fallback_path_in(&dir, vault, host)) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

fn write_owner_only(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(TMP_SUFFIX);
    let tmp = PathBuf::from(tmp);
    match std::fs::remove_file(&tmp) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, OWNER_ONLY);
    options.open(&tmp)?.write_all(bytes)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VAULT: Vault = Vault {
        keyring_service: "krad-ade-test",
        fallback_dir: "gitlab-logins",
    };

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("krad-store-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).unwrap_or_default();
        dir
    }

    #[test]
    fn the_fallback_file_name_is_safe_for_any_host() {
        let path = fallback_path_in(
            Path::new("/config"),
            &VAULT,
            "https://gitlab.example.test:8443",
        );
        assert_eq!(
            path,
            Path::new("/config/gitlab-logins/https___gitlab.example.test_8443.json")
        );
    }

    #[test]
    fn a_rewrite_replaces_the_login_and_only_the_owner_reads_it() -> std::io::Result<()> {
        let dir = temp_dir("gitlab-login");
        let path = fallback_path_in(&dir, &VAULT, "gitlab.example.test");
        write_owner_only(&path, b"old")?;
        write_owner_only(&path, b"new")?;
        assert_eq!(std::fs::read(&path)?, b"new");
        assert_eq!(std::fs::read_dir(path.parent().unwrap_or(&dir))?.count(), 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path)?.permissions().mode();
            assert_eq!(mode & 0o777, OWNER_ONLY);
        }
        std::fs::remove_dir_all(dir)
    }

    #[test]
    fn a_memory_vault_keeps_logins_apart_from_the_system_and_from_other_vaults(
    ) -> Result<(), LoginStoreError> {
        const OTHER: Vault = Vault {
            keyring_service: "krad-ade-test-other",
            fallback_dir: "other-logins",
        };
        let secrets = Secrets::in_memory();
        write_login(&secrets, &VAULT, "host", &"kept".to_owned())?;
        let found: Option<(String, LoginPlace)> = find_login(&secrets, &VAULT, "host")?;
        assert_eq!(found, Some(("kept".to_owned(), LoginPlace::Keyring)));
        let elsewhere: Option<(String, LoginPlace)> = find_login(&secrets, &OTHER, "host")?;
        assert_eq!(elsewhere, None);
        let fresh: Option<(String, LoginPlace)> =
            find_login(&Secrets::in_memory(), &VAULT, "host")?;
        assert_eq!(fresh, None);
        delete_login(&secrets, &VAULT, "host")?;
        let gone: Option<(String, LoginPlace)> = find_login(&secrets, &VAULT, "host")?;
        assert_eq!(gone, None);
        assert_eq!(format!("{secrets:?}"), "Secrets(\"Memory\")");
        Ok(())
    }

    #[test]
    fn keyring_errors_never_carry_the_secret() {
        let error = LoginStoreError::from(KeyringError::BadEncoding(b"secret".to_vec()));
        assert!(matches!(error, LoginStoreError::Unreadable));
        assert!(!format!("{error:?}").contains("secret"));
    }
}
