use crate::features::editor::files::{read_bounded_on, Bounded};
use krad_host::HostLink;
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const NOT_TEXT: &str = "Only text files up to 1 MiB are checked";

pub(super) fn read(link: &HostLink, root: &Path, relative: &Path) -> io::Result<String> {
    if relative.components().next().is_none() {
        return Err(io::Error::other("Outside this project"));
    }
    let Bounded::Within(bytes) = read_bounded_on(link, root, relative)? else {
        return Err(io::Error::other(NOT_TEXT));
    };
    if bytes.contains(&0) {
        return Err(io::Error::other(NOT_TEXT));
    }
    String::from_utf8(bytes).map_err(|_| io::Error::other("File is not UTF-8"))
}

pub(super) const DRAFT_PAUSE: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct DraftRevision(u64);

impl DraftRevision {
    pub(crate) const fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum DraftChange {
    Edited {
        root: PathBuf,
        relative: PathBuf,
        revision: DraftRevision,
        text: String,
    },
    Saved {
        root: PathBuf,
        relative: PathBuf,
        text: String,
    },
    Dropped {
        root: PathBuf,
        relative: PathBuf,
    },
}

pub(super) struct Draft {
    pub(super) revision: DraftRevision,
    pub(super) text: String,
    changed: Instant,
}

#[derive(Default)]
pub(super) struct Drafts {
    projects: HashMap<PathBuf, HashMap<PathBuf, Draft>>,
}

impl Drafts {
    pub(super) fn edit(
        &mut self,
        root: PathBuf,
        relative: PathBuf,
        revision: DraftRevision,
        text: String,
        now: Instant,
    ) {
        let files = self.projects.entry(root).or_default();
        if files
            .get(&relative)
            .is_some_and(|draft| draft.revision >= revision)
        {
            return;
        }
        files.insert(
            relative,
            Draft {
                revision,
                text,
                changed: now,
            },
        );
    }

    pub(super) fn forget(&mut self, root: &Path, relative: &Path) {
        let Some(files) = self.projects.get_mut(root) else {
            return;
        };
        files.remove(relative);
        if files.is_empty() {
            self.projects.remove(root);
        }
    }

    pub(super) fn latest(&self, root: &Path, relative: &Path) -> Option<&Draft> {
        self.projects.get(root)?.get(relative)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stamp(u64);

impl From<&str> for Stamp {
    fn from(text: &str) -> Self {
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        Self(hasher.finish())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Held {
    Disk(Stamp),
    Draft(DraftRevision),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step {
    Idle,
    Wait(Duration),
    Share,
    Revert,
}

pub(super) fn step(held: Held, draft: Option<&Draft>, now: Instant) -> Step {
    match (held, draft) {
        (Held::Draft(revision), Some(draft)) if revision == draft.revision => Step::Idle,
        (_, Some(draft)) => {
            let due = draft.changed + DRAFT_PAUSE;
            due.checked_duration_since(now)
                .filter(|wait| !wait.is_zero())
                .map_or(Step::Share, Step::Wait)
        }
        (Held::Draft(_), None) => Step::Revert,
        (Held::Disk(_), None) => Step::Idle,
    }
}

#[cfg(test)]
mod tests {
    use super::read;
    use crate::features::editor::files;
    use krad_domain::new_uuid;
    use krad_host::HostLink;
    use std::{fs, io, path::Path, path::PathBuf};

    const LIMIT: usize = 1024 * 1024;

    struct Folder(PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn editor_and_documents_share_limits_and_refuse_escapes() -> io::Result<()> {
        let folder = Folder(std::env::temp_dir().join(format!("rune-document-{}", new_uuid())));
        let outside = Folder(std::env::temp_dir().join(format!("rune-outside-{}", new_uuid())));
        fs::create_dir_all(&folder.0)?;
        fs::create_dir_all(&outside.0)?;
        fs::write(outside.0.join("secret.txt"), "secret")?;
        fs::write(folder.0.join("full.txt"), "a".repeat(LIMIT))?;
        fs::write(folder.0.join("over.txt"), "a".repeat(LIMIT + 1))?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(outside.0.join("secret.txt"), folder.0.join("link.txt"))?;
        assert_eq!(
            read(&HostLink::Local, &folder.0, Path::new("full.txt"))?.len(),
            LIMIT
        );
        assert_eq!(
            files::read_on(&HostLink::Local, &folder.0, Path::new("full.txt"))
                .map_err(io::Error::other)?
                .len(),
            1
        );
        let refused = ["", "over.txt", "link.txt", "../secret.txt"];
        for path in refused {
            assert!(
                read(&HostLink::Local, &folder.0, Path::new(path)).is_err(),
                "{path}"
            );
        }
        for path in &refused[1..] {
            assert!(
                files::read_on(&HostLink::Local, &folder.0, Path::new(path)).is_err(),
                "{path}"
            );
        }
        assert!(read(&HostLink::Local, &folder.0, &outside.0.join("secret.txt")).is_err());
        Ok(())
    }
}
