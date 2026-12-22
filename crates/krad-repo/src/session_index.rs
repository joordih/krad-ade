mod pinned;
pub use pinned::pinned_patch;
mod listing;
#[cfg(test)]
mod tests;

use krad_domain::{FilePatch, GitObjectId, HunkFingerprint, LineCount, PatchBody, PatchStatus};
use krad_host::HostLink;
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use crate::changes::{untracked_files, MAX_UNTRACKED_BYTES};
use crate::git::{required_repo_root, run_git, run_git_within};
use crate::patch::parse_patch;
use crate::process::git_output;
use crate::session_changes::{object_id, ScratchIndex, SESSION_DIFF_ARGS};
use crate::RepoError;
use listing::{parse_listing, Listed};

const LITERAL_PATHSPECS: &str = "--literal-pathspecs";
const PATHSPEC_SEPARATOR: &str = "--";
const LISTING_ARGS: [&str; 10] = [
    "diff",
    "--raw",
    "--numstat",
    "-z",
    "--no-abbrev",
    "--no-renames",
    "--no-ext-diff",
    "--no-textconv",
    "--no-relative",
    "--ignore-submodules=none",
];
const HEAD_TREE_ARGS: [&str; 4] = ["rev-parse", "--verify", "--quiet", "HEAD^{tree}"];
const OBJECT_FORMAT_ARGS: [&str; 2] = ["rev-parse", "--show-object-format"];
const SHA256_FORMAT: &str = "sha256";
const EMPTY_TREE_SHA1: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
const EMPTY_TREE_SHA256: &str = "6ef19b41225c5369f1c104d45d8d85efa9b057b53b14b4b9b939dd74decc5321";
const HASH_OBJECT_ARGS: [&str; 1] = ["hash-object"];
const INTENT_TO_ADD_ARGS: [&str; 2] = ["add", "--intent-to-add"];
const NEW_FILE_ARGS: [&str; 11] = [
    "diff",
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--full-index",
    "--binary",
    "--src-prefix=a/",
    "--dst-prefix=b/",
    "--no-index",
    PATHSPEC_SEPARATOR,
    "/dev/null",
];
const NEW_FILE_COMMAND: &str = "git diff --no-index";
const DIFFERS: i32 = 1;
const SCRATCH_WAIT: Duration = Duration::from_mins(2);
const NEWLINE: u8 = b'\n';
const NUL: u8 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Indexed,
    Untracked,
    Returning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionIndex {
    pub repo: PathBuf,
    pub base: GitObjectId,
    pub files: Vec<FilePatch>,
    pub total: LineCount,
    origins: HashMap<PathBuf, Origin>,
}

struct Row {
    patch: FilePatch,
    count: LineCount,
    origin: Origin,
}

impl Row {
    fn new(path: PathBuf, listed: Listed, count: LineCount, origin: Origin) -> Self {
        let fingerprint = HunkFingerprint::new([path.as_os_str().as_encoded_bytes()]);
        Self {
            patch: FilePatch {
                path,
                status: listed.status,
                old_id: listed.old_id,
                new_id: listed.new_id,
                body: PatchBody::Text(Vec::new()),
                fingerprint,
            },
            count,
            origin,
        }
    }
}

/// # Errors
///
/// Returns [`RepoError::OutsideRepository`] when `root` is not inside a
/// repository and [`RepoError::Git`] when git cannot list the changes, as when
/// the baseline is no longer in the repository.
pub fn session_index(
    host: &HostLink,
    root: &Path,
    baseline: Option<&GitObjectId>,
) -> Result<SessionIndex, RepoError> {
    list_session(host, root, baseline, true)
}

impl SessionIndex {
    /// # Errors
    ///
    /// Returns the Git error if the merge base or changed paths cannot be read.
    pub fn variant_paths(host: &HostLink, base: &Path, root: &Path) -> Result<Self, RepoError> {
        let fork = crate::variant::variant_fork(host, base, root)?;
        Self::paths_only(host, root, Some(&fork))
    }

    /// # Errors
    ///
    /// Returns the repository error when Git cannot list changed paths.
    pub fn paths_only(
        host: &HostLink,
        root: &Path,
        baseline: Option<&GitObjectId>,
    ) -> Result<Self, RepoError> {
        list_session(host, root, baseline, false)
    }
}

fn list_session(
    host: &HostLink,
    root: &Path,
    baseline: Option<&GitObjectId>,
    totals: bool,
) -> Result<SessionIndex, RepoError> {
    let repo = required_repo_root(host, root)?;
    let base = match baseline {
        Some(baseline) => baseline.clone(),
        None => head_tree(host, &repo)?,
    };
    let mut args = git_args(&LISTING_ARGS, Some(&base), &[]);
    if !totals {
        args.retain(|arg| arg != "--numstat");
    }
    let (listed, counts) = parse_listing(&run_git(host, &repo, &args)?);
    let untracked: HashSet<PathBuf> = untracked_files(host, &repo)?.into_iter().collect();
    let mut rows = Vec::with_capacity(listed.len() + untracked.len());
    let mut returning = Vec::new();
    for (path, entry) in listed {
        if entry.status == PatchStatus::Deleted && untracked.contains(&path) {
            returning.push((path, entry.old_id));
            continue;
        }
        let count = counts.get(&path).copied().unwrap_or_default();
        rows.push(Row::new(path, entry, count, Origin::Indexed));
    }
    let came_back: HashSet<&PathBuf> = returning.iter().map(|(path, _)| path).collect();
    for path in untracked.iter().filter(|path| !came_back.contains(path)) {
        let count = if totals {
            counted_lines(host, &repo.join(path))
        } else {
            LineCount::default()
        };
        let added = Listed {
            status: PatchStatus::Added,
            old_id: None,
            new_id: None,
        };
        rows.push(Row::new(path.clone(), added, count, Origin::Untracked));
    }
    if totals {
        rows.extend(changed_returning(host, &repo, &base, returning)?);
    } else {
        for (path, old_id) in returning {
            let item = Listed {
                status: PatchStatus::Modified,
                old_id,
                new_id: None,
            };
            rows.push(Row::new(
                path,
                item,
                LineCount::default(),
                Origin::Returning,
            ));
        }
    }
    rows.sort_by(|left, right| left.patch.path.cmp(&right.patch.path));
    let total = rows
        .iter()
        .fold(LineCount::default(), |total, row| total + row.count);
    let origins = rows
        .iter()
        .map(|row| (row.patch.path.clone(), row.origin))
        .collect();
    Ok(SessionIndex {
        repo,
        base,
        files: rows.into_iter().map(|row| row.patch).collect(),
        total,
        origins,
    })
}

/// # Errors
///
/// Returns [`RepoError::OutsideRepository`] when `path` is not a plain path
/// inside the repository, [`RepoError::Stale`] when the file no longer differs
/// from the base and [`RepoError::Git`] when git cannot diff it.
pub fn session_file(
    host: &HostLink,
    index: &SessionIndex,
    path: &Path,
) -> Result<FilePatch, RepoError> {
    let plain = path.components().next().is_some()
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_)));
    if !plain {
        return Err(RepoError::OutsideRepository(path.display().to_string()));
    }
    let repo = index.repo.as_path();
    let paths = [path];
    let diff_args = || git_args(&SESSION_DIFF_ARGS, Some(&index.base), &paths);
    let stdout = match index.origins.get(path).copied().unwrap_or(Origin::Indexed) {
        Origin::Indexed => run_git(host, repo, &diff_args())?,
        Origin::Untracked => new_file_patch(host, repo, path)?,
        Origin::Returning => with_intent_to_add(host, repo, &paths, &diff_args())?,
    };
    parse_patch(&String::from_utf8_lossy(&stdout))
        .into_iter()
        .find(|patch| patch.path == path)
        .ok_or_else(|| RepoError::Stale(path.display().to_string()))
}

fn git_args(args: &[&str], base: Option<&GitObjectId>, paths: &[&Path]) -> Vec<OsString> {
    let mut command: Vec<OsString> = std::iter::once(LITERAL_PATHSPECS)
        .chain(args.iter().copied())
        .map(OsString::from)
        .collect();
    command.extend(base.map(|base| OsString::from(base.as_str())));
    command.push(OsString::from(PATHSPEC_SEPARATOR));
    command.extend(paths.iter().map(|path| path.as_os_str().to_owned()));
    command
}

fn head_tree(host: &HostLink, repo: &Path) -> Result<GitObjectId, RepoError> {
    let output = git_output(host, repo, &HEAD_TREE_ARGS)?;
    if output.status.success() {
        return object_id(&output.stdout, HEAD_TREE_ARGS[0]);
    }
    let format = run_git(host, repo, &OBJECT_FORMAT_ARGS)?;
    let empty = if String::from_utf8_lossy(&format).trim() == SHA256_FORMAT {
        EMPTY_TREE_SHA256
    } else {
        EMPTY_TREE_SHA1
    };
    object_id(empty.as_bytes(), OBJECT_FORMAT_ARGS[0])
}

fn counted_lines(host: &HostLink, file: &Path) -> LineCount {
    let small = host
        .metadata(file)
        .is_ok_and(|metadata| metadata.len <= MAX_UNTRACKED_BYTES);
    let Some(bytes) = small.then(|| host.read_all(file).ok()).flatten() else {
        return LineCount::default();
    };
    if bytes.contains(&NUL) {
        return LineCount::default();
    }
    let lines = bytes.split_inclusive(|byte| *byte == NEWLINE).count();
    LineCount {
        added: u32::try_from(lines).unwrap_or(u32::MAX),
        removed: 0,
    }
}

fn changed_returning(
    host: &HostLink,
    repo: &Path,
    base: &GitObjectId,
    returning: Vec<(PathBuf, Option<GitObjectId>)>,
) -> Result<Vec<Row>, RepoError> {
    if returning.is_empty() {
        return Ok(Vec::new());
    }
    let paths: Vec<&Path> = returning.iter().map(|(path, _)| path.as_path()).collect();
    let hashed = run_git(host, repo, &git_args(&HASH_OBJECT_ARGS, None, &paths))?;
    let changed: Vec<(PathBuf, Option<GitObjectId>, GitObjectId)> = returning
        .into_iter()
        .zip(String::from_utf8_lossy(&hashed).lines())
        .filter_map(|((path, old_id), line)| {
            let current = line.parse::<GitObjectId>().ok()?;
            (old_id.as_ref() != Some(&current)).then_some((path, old_id, current))
        })
        .collect();
    if changed.is_empty() {
        return Ok(Vec::new());
    }
    let paths: Vec<&Path> = changed.iter().map(|(path, _, _)| path.as_path()).collect();
    let listing_args = git_args(&LISTING_ARGS, Some(base), &paths);
    let (_, counts) = parse_listing(&with_intent_to_add(host, repo, &paths, &listing_args)?);
    Ok(changed
        .into_iter()
        .map(|(path, old_id, current)| {
            let count = counts.get(&path).copied().unwrap_or_default();
            let listed = Listed {
                status: PatchStatus::Modified,
                old_id,
                new_id: Some(current),
            };
            Row::new(path, listed, count, Origin::Returning)
        })
        .collect())
}

fn with_intent_to_add(
    host: &HostLink,
    repo: &Path,
    paths: &[&Path],
    args: &[OsString],
) -> Result<Vec<u8>, RepoError> {
    let scratch = ScratchIndex::new(host, repo)?;
    let env = scratch.env();
    let added = git_args(&INTENT_TO_ADD_ARGS, None, paths);
    let stdout = run_git_within(host, repo, &added, &env, SCRATCH_WAIT)
        .and_then(|_| run_git_within(host, repo, args, &env, SCRATCH_WAIT));
    let removed = scratch.remove(host);
    let stdout = stdout?;
    removed?;
    Ok(stdout)
}

fn new_file_patch(host: &HostLink, repo: &Path, path: &Path) -> Result<Vec<u8>, RepoError> {
    let mut args: Vec<OsString> = NEW_FILE_ARGS.iter().map(OsString::from).collect();
    args.push(path.as_os_str().to_owned());
    let output = git_output(host, repo, &args)?;
    match output.status.code() {
        Some(0 | DIFFERS) => Ok(output.stdout),
        _ => Err(RepoError::Git {
            command: NEW_FILE_COMMAND.to_owned(),
            message: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        }),
    }
}
