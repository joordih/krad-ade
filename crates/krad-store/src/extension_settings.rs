use crate::layout::write_atomically;
use krad_domain::ExtensionSettings;
use std::io::{Error, ErrorKind, Result};
use std::path::Path;

const EXTENSION_SETTINGS_FILE_NAME: &str = "extension-settings.json";

/// # Errors
///
/// Fails when the file exists but cannot be read or holds something else.
pub fn read_extension_settings_in(dir: &Path) -> Result<ExtensionSettings> {
    match std::fs::read(dir.join(EXTENSION_SETTINGS_FILE_NAME)) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|error| Error::new(ErrorKind::InvalidData, error)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(ExtensionSettings::default()),
        Err(error) => Err(error),
    }
}

/// # Errors
///
/// Fails when the file cannot be written in the folder.
pub fn write_extension_settings_in(dir: &Path, settings: &ExtensionSettings) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(settings)
        .map_err(|error| Error::new(ErrorKind::InvalidData, error))?;
    write_atomically(&dir.join(EXTENSION_SETTINGS_FILE_NAME), &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::ExtensionSettingValue;

    #[test]
    fn values_live_in_the_given_folder_and_a_damaged_file_is_not_taken_for_empty(
    ) -> std::result::Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("krad-values-{}", krad_domain::new_uuid()));
        std::fs::create_dir(&dir)?;
        assert_eq!(
            read_extension_settings_in(&dir)?,
            ExtensionSettings::default()
        );
        let mut settings = ExtensionSettings::default();
        settings.set(
            &"spotify".parse()?,
            "compact",
            ExtensionSettingValue::Toggle(true),
        );
        write_extension_settings_in(&dir, &settings)?;
        assert_eq!(read_extension_settings_in(&dir)?, settings);
        std::fs::write(dir.join(EXTENSION_SETTINGS_FILE_NAME), "{")?;
        assert!(read_extension_settings_in(&dir).is_err());
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }
}
