use super::Model;
use krad_domain::{ChangeKind, GroupGit, LineCount, PatchStatus};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Default)]
pub(super) struct Shown {
    root: PathBuf,
    read: Option<Arc<GroupGit>>,
}

impl Shown {
    fn matches(&self, root: &Path, read: Option<&Arc<GroupGit>>) -> bool {
        self.root == root
            && match (&self.read, read) {
                (Some(kept), Some(read)) => Arc::ptr_eq(kept, read),
                (None, None) => true,
                _ => false,
            }
    }
}

impl Model {
    pub(crate) fn show_git(&mut self, root: &Path, read: Option<&Arc<GroupGit>>) -> bool {
        if self.git.matches(root, read) {
            return false;
        }
        let shown = self.shows_git();
        self.git_branch = None;
        self.git_totals = LineCount::default();
        self.git_statuses.clear();
        if let Some(git) = read {
            self.git_branch.clone_from(&git.status.branch);
            if let Ok(folder) = root.strip_prefix(&git.repo_root) {
                self.git_totals = totals(git, folder);
                self.git_statuses = statuses(git, folder);
            }
        }
        self.git = Shown {
            root: root.to_owned(),
            read: read.cloned(),
        };
        shown || self.shows_git()
    }

    fn shows_git(&self) -> bool {
        self.git_branch.is_some()
            || self.git_totals != LineCount::default()
            || !self.git_statuses.is_empty()
    }
}

fn totals(git: &GroupGit, folder: &Path) -> LineCount {
    git.lines
        .iter()
        .filter(|(path, _)| path.starts_with(folder))
        .fold(LineCount::default(), |total, (_, count)| total + *count)
}

pub(super) fn statuses(git: &GroupGit, folder: &Path) -> HashMap<PathBuf, PatchStatus> {
    git.status
        .changes
        .iter()
        .filter_map(|change| {
            let path = change.path.strip_prefix(folder).ok()?;
            Some((path.to_path_buf(), status(change.kind)))
        })
        .collect()
}

const fn status(kind: ChangeKind) -> PatchStatus {
    match kind {
        ChangeKind::Added | ChangeKind::Untracked => PatchStatus::Added,
        ChangeKind::Deleted => PatchStatus::Deleted,
        ChangeKind::Modified | ChangeKind::Renamed | ChangeKind::Conflicted => {
            PatchStatus::Modified
        }
    }
}
