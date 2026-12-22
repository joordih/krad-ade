use super::{
    git_args, head_tree, new_file_patch, parse_patch, run_git, FilePatch, GitObjectId, HostLink,
    Path, RepoError,
};
use std::path::Component;

const DIFF: &[&str] = &["diff"];
const SHOW: &[&str] = &["show", "--format=", "--diff-merges=first-parent"];
const PATCH: &[&str] = &[
    "--patch",
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--no-renames",
    "--full-index",
    "--relative",
    "--src-prefix=a/",
    "--dst-prefix=b/",
];
const UNTRACKED: &[&str] = &["ls-files", "--others", "--exclude-standard", "-z"];

/// # Errors
///
/// Returns the Git or filesystem error if the requested file cannot be compared.
pub fn pinned_patch(
    host: &HostLink,
    root: &Path,
    path: &Path,
    commit: Option<&GitObjectId>,
) -> Result<Option<FilePatch>, RepoError> {
    if path.as_os_str().is_empty()
        || !path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err(RepoError::OutsideRepository(path.display().to_string()));
    }
    let base;
    let (verb, object) = if let Some(id) = commit {
        (SHOW, id)
    } else {
        base = head_tree(host, root)?;
        (DIFF, &base)
    };
    let args = [verb, PATCH].concat();
    let mut bytes = run_git(host, root, &git_args(&args, Some(object), &[path]))?;
    if bytes.is_empty() && commit.is_none() {
        let names = run_git(host, root, &git_args(UNTRACKED, None, &[path]))?;
        if names.strip_suffix(&[0]) == Some(path.as_os_str().as_encoded_bytes()) {
            bytes = new_file_patch(host, root, path)?;
        }
    }
    Ok(parse_patch(&String::from_utf8_lossy(&bytes))
        .into_iter()
        .find(|patch| patch.path == path))
}
