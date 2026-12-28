#[cfg(unix)]
#[path = "random/unix.rs"]
mod system;
#[cfg(windows)]
#[path = "random/windows.rs"]
mod system;

use krad_domain::{InstallId, PairingCode, PairingToken, PAIRING_CODE_ALPHABET, PAIRING_CODE_LEN};
use std::error::Error;
use std::fmt::Write as _;
use std::io;
use std::str::FromStr;

pub(crate) const TOKEN_BYTES: usize = 32;
const INSTALL_ID_BYTES: usize = 16;

type Fill = fn(&mut [u8]) -> io::Result<()>;

fn hex_from(bytes: usize, fill: Fill) -> io::Result<String> {
    let mut buffer = vec![0; bytes];
    fill(&mut buffer)?;
    Ok(buffer
        .iter()
        .fold(String::with_capacity(bytes * 2), |mut text, byte| {
            write!(text, "{byte:02x}").ok();
            text
        }))
}

fn parsed<T>(text: &str) -> io::Result<T>
where
    T: FromStr,
    T::Err: Error + Send + Sync + 'static,
{
    text.parse().map_err(io::Error::other)
}

fn install_id_from(fill: Fill) -> io::Result<InstallId> {
    parsed(&hex_from(INSTALL_ID_BYTES, fill)?)
}

fn pairing_token_from(fill: Fill) -> io::Result<PairingToken> {
    parsed(&hex_from(TOKEN_BYTES, fill)?)
}

fn pairing_code_from(fill: Fill) -> io::Result<PairingCode> {
    let mut buffer = [0; PAIRING_CODE_LEN];
    fill(&mut buffer)?;
    let code: String = buffer
        .iter()
        .map(|byte| {
            char::from(PAIRING_CODE_ALPHABET[usize::from(*byte) % PAIRING_CODE_ALPHABET.len()])
        })
        .collect();
    parsed(&code)
}

pub(crate) fn random_hex(bytes: usize) -> io::Result<String> {
    hex_from(bytes, system::fill)
}

/// # Errors
///
/// Fails when the system random source fails.
pub fn new_install_id() -> io::Result<InstallId> {
    install_id_from(system::fill)
}

/// # Errors
///
/// Fails when the system random source fails.
pub fn new_pairing_token() -> io::Result<PairingToken> {
    pairing_token_from(system::fill)
}

/// # Errors
///
/// Fails when the system random source fails.
pub fn new_pairing_code() -> io::Result<PairingCode> {
    pairing_code_from(system::fill)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BROKEN: io::ErrorKind = io::ErrorKind::PermissionDenied;

    fn broken(buffer: &mut [u8]) -> io::Result<()> {
        buffer.fill(7);
        Err(BROKEN.into())
    }

    #[test]
    fn random_hex_has_the_asked_length_and_differs() -> io::Result<()> {
        let first = random_hex(TOKEN_BYTES)?;
        assert_eq!(first.len(), TOKEN_BYTES * 2);
        assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_ne!(random_hex(TOKEN_BYTES)?, first);
        Ok(())
    }

    #[test]
    fn new_ids_codes_and_tokens_are_valid_and_differ() -> io::Result<()> {
        assert_ne!(new_install_id()?, new_install_id()?);
        assert_ne!(new_pairing_code()?, new_pairing_code()?);
        assert_ne!(new_pairing_token()?.expose(), new_pairing_token()?.expose());
        Ok(())
    }

    #[test]
    fn nothing_is_made_when_the_system_random_source_fails() {
        let failures = [
            hex_from(TOKEN_BYTES, broken).err(),
            install_id_from(broken).err(),
            pairing_token_from(broken).err(),
            pairing_code_from(broken).err(),
        ];
        for failure in failures {
            assert_eq!(failure.map(|error| error.kind()), Some(BROKEN));
        }
    }
}
