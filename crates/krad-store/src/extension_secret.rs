use krad_domain::{ExtensionSecret, ExtensionSecretKey};

use crate::vault::{
    delete_login, find_login, write_login, LoginPlace, LoginStoreError, Secrets, Vault,
};

const EXTENSION_VAULT: Vault = Vault {
    keyring_service: "krad-ade-extensions",
    fallback_dir: "extension-secrets",
};

impl Secrets {
    /// # Errors
    ///
    /// Fails when the keyring or the fallback file cannot be read, or holds
    /// something else than a secret.
    pub fn find_extension_secret(
        &self,
        key: &ExtensionSecretKey,
    ) -> Result<Option<(ExtensionSecret, LoginPlace)>, LoginStoreError> {
        find_login(self, &EXTENSION_VAULT, &key.to_string())
    }

    /// # Errors
    ///
    /// Fails when neither the keyring nor the config folder can be written.
    pub fn write_extension_secret(
        &self,
        key: &ExtensionSecretKey,
        secret: &ExtensionSecret,
    ) -> Result<(), LoginStoreError> {
        write_login(self, &EXTENSION_VAULT, &key.to_string(), secret)
    }

    /// # Errors
    ///
    /// Fails when either holds a secret that cannot be removed.
    pub fn delete_extension_secret(&self, key: &ExtensionSecretKey) -> Result<(), LoginStoreError> {
        delete_login(self, &EXTENSION_VAULT, &key.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_kept_and_forgotten_per_extension() -> Result<(), Box<dyn std::error::Error>> {
        let secrets = Secrets::in_memory();
        let key = ExtensionSecretKey::new(&"docker".parse()?, "token");
        let other = ExtensionSecretKey::new(&"spotify".parse()?, "token");
        secrets.write_extension_secret(&key, &ExtensionSecret::new("t-1".into()))?;
        let found = secrets.find_extension_secret(&key)?;
        assert_eq!(
            found.map(|(secret, _)| secret.expose().to_owned()),
            Some("t-1".into())
        );
        assert!(secrets.find_extension_secret(&other)?.is_none());
        secrets.delete_extension_secret(&key)?;
        assert!(secrets.find_extension_secret(&key)?.is_none());
        Ok(())
    }
}
