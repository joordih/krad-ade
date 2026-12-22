use krad_host::HostLink;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::git::{repo_root, run_git};
use crate::on_host;
use crate::RepoError;
use krad_domain::EntryKind;
pub use krad_domain::IndexEntry;

const LS_FILES_ARGS: [&str; 5] = [
    "ls-files",
    "--cached",
    "--others",
    "--exclude-standard",
    "-z",
];
const RECORD_SEPARATOR: u8 = 0;
const HIDDEN_PREFIX: char = '.';
const MAX_WALKED_FILES: usize = 20_000;

fn entry_name(entry: &IndexEntry) -> String {
    entry
        .path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().to_lowercase())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileIndex {
    entries: Vec<IndexEntry>,
}

impl FileIndex {
    #[must_use]
    pub fn new(files: impl IntoIterator<Item = PathBuf>) -> Self {
        let files: BTreeSet<PathBuf> = files.into_iter().collect();
        let folders: BTreeSet<PathBuf> = files
            .iter()
            .flat_map(|file| file.ancestors().skip(1))
            .filter(|folder| !folder.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .collect();
        let entries = folders
            .into_iter()
            .map(|path| IndexEntry {
                path,
                kind: EntryKind::Directory,
            })
            .chain(files.into_iter().map(|path| IndexEntry {
                path,
                kind: EntryKind::File,
            }))
            .collect();
        Self { entries }
    }

    pub fn files(&self) -> impl Iterator<Item = &Path> {
        self.entries
            .iter()
            .filter(|entry| entry.kind == EntryKind::File)
            .map(|entry| entry.path.as_path())
    }

    #[must_use]
    pub fn search(&self, query: &str, limit: usize) -> Vec<&IndexEntry> {
        let query = query.to_lowercase();
        let mut found: Vec<(bool, bool, usize, &IndexEntry)> = self
            .entries
            .iter()
            .filter_map(|entry| {
                let path = entry.path.to_string_lossy().to_lowercase();
                if !path.contains(&query) {
                    return None;
                }
                let name = entry_name(entry);
                Some((
                    !name.starts_with(&query),
                    !name.contains(&query),
                    path.len(),
                    entry,
                ))
            })
            .collect();
        found.sort_by_key(|(prefix, inside, length, _)| (*prefix, *inside, *length));
        found
            .into_iter()
            .take(limit)
            .map(|(_, _, _, entry)| entry)
            .collect()
    }
}

/// # Errors
///
/// Returns [`RepoError`] when git fails or the folder cannot be read.
pub fn index_files(host: &HostLink, root: &Path) -> Result<FileIndex, RepoError> {
    if repo_root(host, root)?.is_none() {
        return Ok(FileIndex::new(plain_files(host, root)?));
    }
    let output = run_git(host, root, &LS_FILES_ARGS)?;
    Ok(FileIndex::new(git_paths(&output)))
}

fn git_paths(output: &[u8]) -> impl Iterator<Item = PathBuf> + '_ {
    output
        .split(|&byte| byte == RECORD_SEPARATOR)
        .filter(|record| !record.is_empty())
        .map(|record| PathBuf::from(String::from_utf8_lossy(record).into_owned()))
}

fn plain_files(host: &HostLink, root: &Path) -> Result<Vec<PathBuf>, RepoError> {
    if !host.is_local() {
        return on_host::list_files(host, root, MAX_WALKED_FILES);
    }
    let mut files = Vec::new();
    walk(host, root, Path::new(""), &mut files)?;
    Ok(files)
}

/// # Errors
///
/// Returns [`RepoError`] when Git fails or the folder cannot be read.
pub fn visit_project_files(
    host: &HostLink,
    root: &Path,
    mut visit: impl FnMut(PathBuf) -> std::ops::ControlFlow<()>,
) -> Result<(), RepoError> {
    if repo_root(host, root)?.is_some() {
        let output = run_git(host, root, &LS_FILES_ARGS)?;
        let _ = git_paths(&output).try_for_each(visit);
    } else {
        for path in plain_files(host, root)? {
            if visit(path).is_break() {
                break;
            }
        }
    }
    Ok(())
}

pub(crate) fn walk(
    host: &HostLink,
    root: &Path,
    relative: &Path,
    files: &mut Vec<PathBuf>,
) -> Result<(), RepoError> {
    for entry in host.read_dir(&root.join(relative))? {
        if files.len() >= MAX_WALKED_FILES {
            return Ok(());
        }
        if entry.name.starts_with(HIDDEN_PREFIX) {
            continue;
        }
        let path = relative.join(&entry.name);
        if entry.metadata.is_dir() && !entry.symlink {
            walk(host, root, &path, files)?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index() -> FileIndex {
        FileIndex::new(
            [
                "src/chat/composer.rs",
                "src/chat.rs",
                "docs/chat-notes.md",
                "README.md",
            ]
            .map(PathBuf::from),
        )
    }

    #[test]
    fn only_files_are_listed_as_files() {
        let index = index();
        let files: Vec<&Path> = index.files().collect();
        assert_eq!(files.len(), 4);
        assert!(!files.contains(&Path::new("src")));
    }

    fn paths(found: &[&IndexEntry]) -> Vec<String> {
        found
            .iter()
            .map(|entry| entry.path.to_string_lossy().replace('\\', "/"))
            .collect()
    }

    #[test]
    fn folders_come_from_the_files_they_hold() {
        let index = index();
        let found = index.search("src", 10);
        assert_eq!(found[0].kind, EntryKind::Directory);
        assert_eq!(paths(&found[..1]), ["src"]);
    }

    #[test]
    fn names_starting_with_the_query_rank_first_then_the_shallowest() {
        let index = index();
        let found = index.search("CHAT", 10);
        assert_eq!(
            paths(&found),
            [
                "src/chat",
                "src/chat.rs",
                "docs/chat-notes.md",
                "src/chat/composer.rs"
            ]
        );
    }

    #[test]
    fn the_result_stops_at_the_limit() {
        assert_eq!(index().search("", 2).len(), 2);
        assert_eq!(index().search("missing", 10), Vec::<&IndexEntry>::new());
    }
}
