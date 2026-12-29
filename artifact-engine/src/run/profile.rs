use std::fs::{self, DirBuilder};
use std::hash::{BuildHasher as _, RandomState};
use std::io;
use std::os::unix::fs::DirBuilderExt as _;
use std::path::PathBuf;

const PRIVATE_DIRECTORY: u32 = 0o700;

pub(super) struct Profile(pub(super) PathBuf);

impl Profile {
    pub(super) fn new() -> io::Result<Self> {
        let root = std::env::temp_dir().canonicalize()?;
        let nonce = RandomState::new().hash_one(std::process::id());
        Self::create(root.join(format!("krad-artifacts-{nonce:016x}")))
    }

    fn create(path: PathBuf) -> io::Result<Self> {
        DirBuilder::new().mode(PRIVATE_DIRECTORY).create(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            crate::note(&error.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt as _, symlink};

    #[test]
    fn only_a_fresh_private_profile_is_removed() -> io::Result<()> {
        let root = Profile::new()?;
        let existing = root.0.join("existing");
        fs::create_dir(&existing)?;
        let link = root.0.join("link");
        symlink(&existing, &link)?;
        assert!(Profile::create(existing.clone()).is_err());
        assert!(Profile::create(link.clone()).is_err());
        let fresh = root.0.join("fresh");
        let profile = Profile::create(fresh.clone())?;
        assert_eq!(
            fs::metadata(&fresh)?.permissions().mode() & 0o777,
            PRIVATE_DIRECTORY
        );
        fs::write(fresh.join("cache"), [])?;
        drop(profile);
        assert!(!fresh.exists());
        assert!(existing.is_dir());
        assert!(link.is_symlink());
        Ok(())
    }
}
