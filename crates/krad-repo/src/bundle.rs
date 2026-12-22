use krad_host::HostLink;
use std::path::Path;

use crate::git::run_git;
use crate::RepoError;

const HEAD: &str = "HEAD";
const UNBORN_HEAD: &str = "Needed a single revision";
const MAX_BUNDLE_BYTES: usize = 50 * 1024 * 1024;
const BYTES_PER_MIB: usize = 1024 * 1024;

/// # Errors
///
/// Returns [`RepoError::Git`] when `repo` is not a git repository, and
/// [`RepoError::TooHeavy`] when the commits weigh more than a bundle may.
pub fn unpushed_commits(
    host: &HostLink,
    repo: &Path,
    remote: &str,
) -> Result<Option<Vec<u8>>, RepoError> {
    match run_git(host, repo, &["rev-parse", "--verify", HEAD]) {
        Err(RepoError::Git { message, .. }) if message.contains(UNBORN_HEAD) => return Ok(None),
        read => read?,
    };
    let pushed = format!("--remotes={remote}");
    let ahead = run_git(
        host,
        repo,
        &["rev-list", "--max-count=1", HEAD, "--not", &pushed],
    )?;
    if ahead.trim_ascii().is_empty() {
        return Ok(None);
    }
    let bundle = run_git(
        host,
        repo,
        &["bundle", "create", "--quiet", "-", HEAD, "--not", &pushed],
    )?;
    if bundle.len() > MAX_BUNDLE_BYTES {
        return Err(RepoError::TooHeavy(MAX_BUNDLE_BYTES / BYTES_PER_MIB));
    }
    Ok(Some(bundle))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ORIGIN_REMOTE;
    use std::error::Error;
    use std::path::PathBuf;
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
        let output = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t", "-C"])
            .arg(dir)
            .args(args)
            .output()?;
        if output.status.success() {
            Ok(String::from_utf8(output.stdout)?.trim().to_owned())
        } else {
            Err(format!("git {args:?} failed").into())
        }
    }

    fn folder() -> Result<PathBuf, Box<dyn Error>> {
        let dir = std::env::temp_dir().join(format!("krad-repo-bundle-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    #[test]
    fn only_commits_the_remote_lacks_are_bundled_and_they_open_in_its_clone(
    ) -> Result<(), Box<dyn Error>> {
        let dir = folder()?;
        let (origin, work, other) = (dir.join("origin"), dir.join("work"), dir.join("other"));
        std::fs::create_dir_all(&origin)?;
        git(&origin, &["init", "--quiet"])?;
        assert_eq!(
            unpushed_commits(&HostLink::Local, &origin, ORIGIN_REMOTE)?,
            None
        );
        git(&origin, &["commit", "--quiet", "--allow-empty", "-m", "a"])?;
        for clone in ["work", "other"] {
            git(&dir, &["clone", "--quiet", "origin", clone])?;
        }
        assert_eq!(
            unpushed_commits(&HostLink::Local, &work, ORIGIN_REMOTE)?,
            None
        );
        git(&work, &["commit", "--quiet", "--allow-empty", "-m", "b"])?;
        let bundle = unpushed_commits(&HostLink::Local, &work, ORIGIN_REMOTE)?
            .ok_or("the commit was not bundled")?;
        let file = dir.join("work.bundle");
        std::fs::write(&file, bundle)?;
        git(&other, &["fetch", "--quiet", &file.to_string_lossy(), HEAD])?;
        assert_eq!(
            git(&other, &["rev-parse", "FETCH_HEAD"])?,
            git(&work, &["rev-parse", HEAD])?
        );
        std::fs::remove_dir_all(&dir)?;
        Ok(())
    }
}
