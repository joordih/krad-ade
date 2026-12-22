use super::{
    apply_patch, object_id, patch_between, run_git, snapshot_tree, status, variant_changes,
    with_patch, GitObjectId, HostLink, RepoError, HEAD_ARGS,
};
use crate::{git::run_git_within, session_changes::ScratchIndex};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    time::Duration,
};

const READ_HEAD: [&str; 2] = ["read-tree", "HEAD"];
const WRITE_TREE: [&str; 1] = ["write-tree"];
const INDEX_DIFF: [&str; 5] = ["diff", "--cached", "--quiet", "HEAD", "--"];
const WAIT: Duration = Duration::from_mins(2);

#[derive(Debug, Clone)]
pub struct VariantApplication {
    base: PathBuf,
    pub head: GitObjectId,
    pub expected: Option<GitObjectId>,
}

fn head(host: &HostLink, root: &Path) -> Result<GitObjectId, RepoError> {
    object_id(&run_git(host, root, &HEAD_ARGS)?, HEAD_ARGS[0])
}

fn expected_tree(host: &HostLink, root: &Path, patch: &OsStr) -> Result<GitObjectId, RepoError> {
    let scratch = ScratchIndex::new(host, root)?;
    let env = scratch.env();
    let result = run_git_within(host, root, &READ_HEAD, &env, WAIT)
        .and_then(|_| {
            run_git_within(
                host,
                root,
                &[OsStr::new("apply"), OsStr::new("--cached"), patch],
                &env,
                WAIT,
            )
        })
        .and_then(|_| run_git_within(host, root, &WRITE_TREE, &env, WAIT))
        .and_then(|out| object_id(&out, WRITE_TREE[0]));
    scratch.remove(host)?;
    result
}

impl VariantApplication {
    #[must_use]
    pub fn from_recovery(base: PathBuf, recovery: &krad_domain::VariantRecovery) -> Self {
        Self {
            base,
            head: recovery.head.clone(),
            expected: recovery.tree.clone(),
        }
    }

    /// # Errors
    ///
    /// Returns a repository error if the clean base cannot receive the winner.
    pub fn apply(
        host: &HostLink,
        base: &Path,
        winner: &Path,
        report: impl FnOnce(RepoError),
    ) -> Result<Self, RepoError> {
        let mut receipt = Self {
            base: base.to_owned(),
            head: head(host, base)?,
            expected: None,
        };
        receipt.ensure_clean(host)?;
        let changes = variant_changes(host, base, winner)?;
        let patch = patch_between(host, winner, &changes.fork, &changes.tree)?;
        if !patch.is_empty() {
            let (expected, cleanup) = with_patch(host, base, &patch, |target| {
                let tree = expected_tree(host, base, target)?;
                receipt.ensure_clean(host)?;
                apply_patch(host, base, target)?;
                Ok(tree)
            })?;
            if let Err(error) = cleanup {
                report(error);
            }
            receipt.expected = Some(expected);
        }
        Ok(receipt)
    }

    fn ensure_clean(&self, host: &HostLink) -> Result<(), RepoError> {
        if head(host, &self.base)? != self.head || !status(host, &self.base)?.changes.is_empty() {
            return Err(RepoError::Uncommitted(self.base.display().to_string()));
        }
        Ok(())
    }

    /// # Errors
    ///
    /// Refuses to undo if HEAD, the staging area or working files have changed.
    pub fn undo(&self, host: &HostLink, report: impl FnOnce(RepoError)) -> Result<(), RepoError> {
        let Some(expected) = &self.expected else {
            return Ok(());
        };
        let patch = patch_between(host, &self.base, expected, &self.head)?;
        let ((), cleanup) = with_patch(host, &self.base, &patch, |target| {
            if head(host, &self.base)? != self.head
                || run_git(host, &self.base, &INDEX_DIFF).is_err()
                || snapshot_tree(host, &self.base)? != *expected
            {
                return Err(RepoError::Stale(self.base.display().to_string()));
            }
            apply_patch(host, &self.base, target)
        })?;
        if let Err(error) = cleanup {
            report(error);
        }
        Ok(())
    }
}
