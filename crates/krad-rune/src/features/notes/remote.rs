use super::{Model, Note, MAX_NOTE_BYTES, MAX_VAULT_BYTES, NOTE_EXTENSION, VAULT_DIR};
use krad_host::{sftp::FileKind, HostLink};
use std::path::Path;

pub(crate) fn load_remote(
    link: &HostLink,
    root: &Path,
    visible: &std::sync::Weak<()>,
) -> Result<Model, String> {
    if link.is_local() || !krad_domain::is_rooted(root) {
        return Err("Remote project unavailable".into());
    }
    read_vault(link, root, visible)
}

fn read_vault(
    link: &HostLink,
    root: &Path,
    visible: &std::sync::Weak<()>,
) -> Result<Model, String> {
    let mut vault = root.to_owned();
    for name in Path::new(VAULT_DIR) {
        check(visible)?;
        vault.push(name);
        match link.symlink_metadata(&vault) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => return Err(format!("{} is not a regular directory", vault.display())),
            Err(error) if error.is_not_found() => return Ok(Model::default()),
            Err(error) => return Err(error.to_string()),
        }
    }
    let mut pending = vec![(vault, String::new())];
    let mut remaining = MAX_VAULT_BYTES;
    let mut notes = Vec::new();
    while let Some((dir, prefix)) = pending.pop() {
        check(visible)?;
        for entry in link.read_dir(&dir).map_err(|error| error.to_string())? {
            let name = &entry.name;
            if entry.symlink
                || name.starts_with('.')
                || name.is_empty()
                || name.contains(['/', '\\', '\0'])
                || entry.path.parent() != Some(&dir)
            {
                continue;
            }
            if entry.metadata.is_dir() {
                pending.push((entry.path, format!("{prefix}{name}/")));
                continue;
            }
            if entry.metadata.kind != FileKind::File
                || !entry
                    .path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case(NOTE_EXTENSION))
            {
                continue;
            }
            check(visible)?;
            let path = format!("{prefix}{name}");
            let bytes = link
                .read_range(&entry.path, 0, MAX_NOTE_BYTES.min(remaining) + 1)
                .map_err(|error| error.to_string())?;
            if bytes.len() as u64 > MAX_NOTE_BYTES {
                return Err(format!("{path} exceeds the 2 MiB note limit"));
            }
            remaining = remaining
                .checked_sub(bytes.len() as u64)
                .ok_or("Vault exceeds the 64 MiB limit")?;
            let body = std::str::from_utf8(&bytes).map_err(|error| format!("{path}: {error}"))?;
            check(visible)?;
            notes.push((path, Note::parse(body)));
        }
    }
    check(visible)?;
    Ok(Model::from_notes(notes).with_images(root, link.clone()))
}

fn check(visible: &std::sync::Weak<()>) -> Result<(), String> {
    super::check_visible(visible).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, sync::Arc};
    type Result = std::result::Result<(), Box<dyn std::error::Error>>;

    struct Folder(std::path::PathBuf);
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn host_reader_checks_paths_size_limits_and_visibility() -> Result {
        let root = Folder(std::env::temp_dir().join(krad_domain::new_uuid()));
        let link = HostLink::Local;
        let token = Arc::new(());
        let visible = Arc::downgrade(&token);
        let load = || read_vault(&link, &root.0, &visible);
        assert!(load_remote(&link, &root.0, &visible).is_err());
        assert!(!load()?.has_note());
        assert!(!root.0.exists());
        let vault = root.0.join(VAULT_DIR);
        fs::create_dir_all(vault.join("folder"))?;
        fs::write(vault.join("folder/test.md"), "# Title\nOriginal")?;
        fs::write(vault.join(".hidden.md"), "# Hidden")?;
        fs::write(vault.join("extra.txt"), "# Text")?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(&root.0, vault.join("cycle"))?;
        let notes = load()?;
        assert_eq!(notes.vault.notes().len(), 1);
        assert_eq!(notes.vault.notes()[0].path, "folder/test.md");
        fs::File::create(vault.join("large.md"))?.set_len(MAX_NOTE_BYTES + 1)?;
        assert!(load().is_err_and(|e| e.contains("2 MiB")));
        drop(token);
        assert!(load().is_err_and(|e| e == "Notes closed"));
        Ok(())
    }
}
