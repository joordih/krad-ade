use krad_domain::{ExtensionId, ExtensionSecret};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::vault::{
    delete_login, find_login, write_login, LoginPlace, LoginStoreError, Secrets, Vault,
};

type ExtensionSecrets = BTreeMap<String, ExtensionSecret>;

const EXTENSION_VAULT: Vault = Vault {
    keyring_service: "krad-ade-extension-credentials",
    fallback_dir: "extension-credentials",
};

const ACCOUNT_SUFFIX: &str = ".account";

#[derive(Clone, Copy)]
enum Account {
    Read,
    Create,
    Retire,
}

fn account_in(
    dir: &Path,
    id: &ExtensionId,
    action: Account,
) -> Result<Option<String>, LoginStoreError> {
    let path = dir
        .join(EXTENSION_VAULT.fallback_dir)
        .join(format!("{id}{ACCOUNT_SUFFIX}"));
    let generation = match std::fs::read_to_string(&path) {
        Ok(value) => value,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            if !matches!(action, Account::Create) {
                return Ok(None);
            }
            let generation = krad_domain::new_uuid();
            crate::layout::write_atomically(&path, generation.as_bytes())?;
            generation
        }
        Err(error) => return Err(error.into()),
    };
    if matches!(action, Account::Retire) {
        std::fs::remove_file(path)?;
    }
    Ok(Some(format!("{id}/{generation}")))
}

#[derive(Debug, Default)]
pub(crate) enum Installation {
    #[default]
    Present,
    Removing,
    Removed,
}

pub(crate) type Installations = Mutex<BTreeMap<ExtensionId, Arc<Mutex<Installation>>>>;
static SYSTEM_INSTALLATIONS: Installations = Mutex::new(BTreeMap::new());

#[derive(Clone, Debug)]
pub struct ExtensionVault {
    secrets: Secrets,
    id: ExtensionId,
    installation: Arc<Mutex<Installation>>,
}

impl Secrets {
    #[must_use]
    pub fn extension_vault(&self, id: &ExtensionId) -> ExtensionVault {
        let installation = self
            .extensions
            .as_deref()
            .unwrap_or(&SYSTEM_INSTALLATIONS)
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(id.clone())
            .or_default()
            .clone();
        ExtensionVault {
            secrets: self.clone(),
            id: id.clone(),
            installation,
        }
    }

    /// # Errors
    ///
    /// Fails when the extension's credentials cannot be removed.
    pub fn delete_extension_secrets(&self, id: &ExtensionId) -> Result<(), LoginStoreError> {
        let vault = self.extension_vault(id);
        let mut installation = vault
            .installation
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if matches!(*installation, Installation::Removed) {
            return Ok(());
        }
        *installation = Installation::Removing;
        if let Some(account) = vault.account(Account::Retire)? {
            delete_login(self, &EXTENSION_VAULT, &account)?;
        }
        *installation = Installation::Removed;
        self.extensions
            .as_deref()
            .unwrap_or(&SYSTEM_INSTALLATIONS)
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
        Ok(())
    }
}

impl ExtensionVault {
    fn access(&self) -> Result<MutexGuard<'_, Installation>, LoginStoreError> {
        let installation = self
            .installation
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match *installation {
            Installation::Present => Ok(installation),
            Installation::Removing | Installation::Removed => {
                Err(LoginStoreError::ExtensionRemoved)
            }
        }
    }

    #[must_use]
    pub fn same_installation(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.installation, &other.installation)
    }

    fn account(&self, action: Account) -> Result<Option<String>, LoginStoreError> {
        if self.secrets.extensions.is_some() {
            return Ok(Some(self.id.to_string()));
        }
        let dir = crate::config_dir().ok_or(LoginStoreError::NoConfigDir)?;
        account_in(&dir, &self.id, action)
    }

    fn saved(
        &self,
        account: &str,
    ) -> Result<Option<(ExtensionSecrets, LoginPlace)>, LoginStoreError> {
        find_login(&self.secrets, &EXTENSION_VAULT, account)
    }

    /// # Errors
    ///
    /// Fails if this installation was removed or its credentials cannot be read.
    pub fn find(
        &self,
        name: &str,
    ) -> Result<Option<(ExtensionSecret, LoginPlace)>, LoginStoreError> {
        let _access = self.access()?;
        let Some(account) = self.account(Account::Read)? else {
            return Ok(None);
        };
        Ok(self
            .saved(&account)?
            .and_then(|(mut values, place)| values.remove(name).map(|value| (value, place))))
    }

    /// # Errors
    ///
    /// Fails if this installation was removed or its credentials cannot be updated.
    pub fn write(&self, name: &str, secret: &ExtensionSecret) -> Result<(), LoginStoreError> {
        let _access = self.access()?;
        let account = self
            .account(Account::Create)?
            .ok_or(LoginStoreError::Unreadable)?;
        let mut values = self
            .saved(&account)?
            .map_or_else(BTreeMap::new, |(values, _)| values);
        values.insert(name.to_owned(), secret.clone());
        write_login(&self.secrets, &EXTENSION_VAULT, &account, &values)
    }

    /// # Errors
    ///
    /// Fails if this installation was removed or its credentials cannot be updated.
    pub fn delete(&self, name: &str) -> Result<(), LoginStoreError> {
        let _access = self.access()?;
        let Some(account) = self.account(Account::Read)? else {
            return Ok(());
        };
        let Some((mut values, _)) = self.saved(&account)? else {
            return Ok(());
        };
        if values.remove(name).is_none() {
            return Ok(());
        }
        if values.is_empty() {
            return delete_login(&self.secrets, &EXTENSION_VAULT, &account);
        }
        write_login(&self.secrets, &EXTENSION_VAULT, &account, &values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removal_revokes_pending_writes_and_forgets_all_keys(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let secrets = Secrets::in_memory();
        let id = "sample".parse()?;
        let old = secrets.extension_vault(&id);
        let other = secrets.extension_vault(&"other".parse()?);
        let value = ExtensionSecret::new("value".into());
        old.write("account", &value)?;
        old.write("token", &value)?;
        other.write("token", &value)?;
        let pending = secrets.clone().extension_vault(&id);
        secrets.delete_extension_secrets(&id)?;
        let fresh = secrets.extension_vault(&id);
        assert!(!old.same_installation(&fresh));
        assert!(matches!(
            pending.write("token", &value),
            Err(LoginStoreError::ExtensionRemoved)
        ));
        assert!(fresh.find("token")?.is_none());
        assert!(fresh.find("account")?.is_none());
        assert!(other.find("token")?.is_some());
        fresh.write("token", &value)?;
        assert!(old.delete("token").is_err());
        assert!(old.find("token").is_err());
        assert!(fresh.find("token")?.is_some());
        Ok(())
    }

    #[test]
    fn reinstallation_never_reuses_a_retired_keyring_account(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(krad_domain::new_uuid());
        let id = "sample".parse()?;
        let old = account_in(&dir, &id, Account::Create)?.ok_or("missing account")?;
        assert_eq!(account_in(&dir, &id, Account::Retire)?, Some(old.clone()));
        assert!(account_in(&dir, &id, Account::Read)?.is_none());
        let new = account_in(&dir, &id, Account::Create)?.ok_or("missing account")?;
        assert_ne!(old, new);
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn deleting_one_secret_keeps_its_siblings() -> Result<(), Box<dyn std::error::Error>> {
        let vault = Secrets::in_memory().extension_vault(&"docker".parse()?);
        vault.write("account", &ExtensionSecret::new("user".into()))?;
        vault.write("token", &ExtensionSecret::new("t-1".into()))?;
        vault.delete("account")?;
        assert!(vault.find("account")?.is_none());
        assert_eq!(
            vault
                .find("token")?
                .map(|(secret, _)| secret.expose().to_owned()),
            Some("t-1".into())
        );
        vault.delete("token")?;
        assert!(vault.find("token")?.is_none());
        Ok(())
    }
}
