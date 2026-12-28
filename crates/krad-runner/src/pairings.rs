#[cfg(any(test, feature = "runtime"))]
mod devices;
mod stored;

#[cfg(any(test, feature = "runtime"))]
pub(crate) use devices::paired_devices;

use krad_domain::{DeviceName, InstallId, Pairing, PairingPermissions, PairingToken, Timestamp};
use krad_host::runner::{clients_dir, ensure_private_dir, pairing_file, webhooks_file};
use krad_host::{new_pairing_token, private_file_options};
use std::fs::{self, File};
use std::io;
use std::path::Path;

use self::stored::{read_stored, write_stored, StoredPairing, TokenHash};

const LOCK_FILE: &str = ".lock";

fn open_lock(root: &Path) -> io::Result<File> {
    let dir = clients_dir(root);
    ensure_private_dir(root)?;
    ensure_private_dir(&dir)?;
    private_file_options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join(LOCK_FILE))
}

pub(super) fn lock_exclusive(root: &Path) -> io::Result<File> {
    let file = open_lock(root)?;
    file.lock()?;
    Ok(file)
}

#[cfg(any(test, feature = "runtime"))]
pub(super) fn lock_shared(root: &Path) -> io::Result<Option<File>> {
    let dir = clients_dir(root);
    if !dir.is_dir() {
        return Ok(None);
    }
    let file = private_file_options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join(LOCK_FILE))?;
    file.lock_shared()?;
    Ok(Some(file))
}

/// # Errors
///
/// Fails when the pairing cannot be written to the runner's folder.
pub fn pair_over_ssh(
    root: &Path,
    install: &InstallId,
    device: DeviceName,
) -> io::Result<PairingToken> {
    pair(root, install, device, PairingPermissions::all())
}

pub(crate) fn pair(
    root: &Path,
    install: &InstallId,
    device: DeviceName,
    permissions: PairingPermissions,
) -> io::Result<PairingToken> {
    pair_with(root, install, device, permissions, new_pairing_token)
}

fn pair_with(
    root: &Path,
    install: &InstallId,
    device: DeviceName,
    permissions: PairingPermissions,
    fresh_token: impl FnOnce() -> io::Result<PairingToken>,
) -> io::Result<PairingToken> {
    let _lock = lock_exclusive(root)?;
    let token = fresh_token()?;
    let stored = StoredPairing {
        token_hash: TokenHash::of(&token),
        device,
        paired_at: Timestamp::now(),
        last_used: None,
        permissions,
    };
    write_stored(&pairing_file(root, install), &stored)?;
    Ok(token)
}

fn remove_if_present(path: &Path) -> io::Result<bool> {
    match fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

pub(crate) fn unpair(root: &Path, install: &InstallId) -> io::Result<bool> {
    if !clients_dir(root).is_dir() {
        return Ok(false);
    }
    let _lock = lock_exclusive(root)?;
    let removed = remove_if_present(&pairing_file(root, install))?;
    remove_if_present(&webhooks_file(root, install))?;
    Ok(removed)
}

pub(crate) fn authorize(root: &Path, pairing: &Pairing) -> Option<PairingPermissions> {
    if !clients_dir(root).is_dir() {
        return None;
    }
    let _lock = lock_exclusive(root).ok()?;
    let path = pairing_file(root, &pairing.install);
    let mut stored = read_stored(&path)?;
    if !stored.token_hash.matches(&pairing.token) {
        return None;
    }
    stored.last_used = Some(Timestamp::now());
    if let Err(error) = write_stored(&path, &stored) {
        tracing::debug!(%error, "the last use of a pairing was not kept");
    }
    Some(stored.permissions)
}

#[cfg(test)]
mod tests;
