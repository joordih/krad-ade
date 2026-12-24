use super::{
    highlight::{highlight_lines, SourceLine},
    Kind, Node,
};
use krad_host::{sftp::FileKind, HostLink};
use std::{
    fs,
    io::{self, Read},
    path::{Component, Path, PathBuf},
};

const MAX_BYTES: u64 = 1024 * 1024;
const MAX_ENTRIES: usize = 4096;
const SHORT_SHA_LEN: usize = 8;

pub(super) fn missing(root: &Path, path: &Path) -> bool {
    checked(root, path).is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
}

fn checked(root: &Path, relative: &Path) -> io::Result<PathBuf> {
    if !root.is_absolute() {
        return Err(io::Error::other("Select a local project"));
    }
    let base = root.canonicalize()?;
    let mut path = base.clone();
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err(io::Error::other("Invalid project path"));
        };
        path.push(name);
        if path.symlink_metadata()?.is_symlink() {
            return Err(io::Error::other("Symbolic links are not supported"));
        }
    }
    let path = path.canonicalize()?;
    if !path.starts_with(base) {
        return Err(io::Error::other("Outside this project"));
    }
    Ok(path)
}

pub(super) fn read_git_head(root: &Path) -> Option<String> {
    let dot_git = root.join(".git");
    let meta = fs::metadata(&dot_git).ok()?;
    let head_path = if meta.is_dir() {
        dot_git.join("HEAD")
    } else if meta.is_file() {
        let pointer = fs::read_to_string(&dot_git).ok()?;
        let raw_dir = pointer.trim().strip_prefix("gitdir:")?.trim();
        let candidate = Path::new(raw_dir);
        let git_dir = if candidate.is_absolute() {
            candidate.to_path_buf()
        } else {
            root.join(candidate)
        };
        git_dir.join("HEAD")
    } else {
        return None;
    };
    let content = fs::read_to_string(head_path).ok()?;
    let trimmed = content.trim();
    if let Some(branch) = trimmed.strip_prefix("ref: refs/heads/") {
        return (!branch.is_empty()).then(|| branch.to_owned());
    }
    if let Some(reference) = trimmed.strip_prefix("ref: ") {
        return reference
            .rsplit('/')
            .next()
            .filter(|name| !name.is_empty())
            .map(str::to_owned);
    }
    (trimmed.len() >= SHORT_SHA_LEN && trimmed.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| trimmed[..SHORT_SHA_LEN].to_owned())
}

pub(super) fn list(root: &Path, dir: &Path, depth: u16) -> io::Result<Vec<Node>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(checked(root, dir)?)? {
        let entry = entry?;
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let kind = entry.file_type()?;
        if !kind.is_dir() && !kind.is_file() {
            continue;
        }
        if entries.len() >= MAX_ENTRIES {
            return Err(io::Error::other("Too many entries in this directory"));
        }
        entries.push(Node {
            path: dir.join(name),
            depth,
            kind: if kind.is_dir() {
                Kind::Closed
            } else {
                Kind::File
            },
        });
    }
    Ok(sorted(entries))
}
fn sorted(mut entries: Vec<Node>) -> Vec<Node> {
    entries.sort_by_cached_key(|n| {
        (
            n.kind == Kind::File,
            n.path.to_string_lossy().to_lowercase(),
        )
    });
    entries
}

pub(super) enum Bounded {
    Within(Vec<u8>),
    TooLarge,
}

pub(super) fn read_bounded(root: &Path, relative: &Path) -> io::Result<Bounded> {
    let file = checked(root, relative)?;
    let metadata = file.symlink_metadata()?;
    if !metadata.is_file() {
        return Err(io::Error::other("Select a regular file"));
    }
    if metadata.len() > MAX_BYTES {
        return Ok(Bounded::TooLarge);
    }
    let mut bytes = Vec::new();
    fs::File::open(file)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Ok(Bounded::TooLarge);
    }
    Ok(Bounded::Within(bytes))
}

fn decode(path: &Path, bytes: &[u8]) -> io::Result<Vec<SourceLine>> {
    if bytes.contains(&0) {
        return Err(io::Error::other("Binary file"));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| io::Error::other("File is not UTF-8"))?;
    Ok(highlight_lines(path, text))
}

pub(super) fn list_on(
    link: &HostLink,
    root: &Path,
    dir: &Path,
    depth: u16,
) -> Result<Vec<Node>, String> {
    if link.is_local() {
        return list(root, dir, depth).map_err(|e| e.to_string());
    }
    if !link.is_ready() {
        return Err("Remote project disconnected".into());
    }
    let path = crate::runtime::files::checked_path(link, root, dir)?;
    if !link
        .symlink_metadata(&path)
        .map_err(|e| e.to_string())?
        .is_dir()
    {
        return Err("Expected a directory".into());
    }
    let mut entries = Vec::new();
    for entry in link.read_dir(&path).map_err(|e| e.to_string())? {
        let name = entry.name;
        if entry.symlink
            || name.is_empty()
            || name.starts_with('.')
            || name.contains(['/', '\\', '\0'])
            || entry.path != path.join(&name)
        {
            continue;
        }
        let kind = if entry.metadata.is_dir() {
            Kind::Closed
        } else if entry.metadata.kind == FileKind::File {
            Kind::File
        } else {
            continue;
        };
        if entries.len() >= MAX_ENTRIES {
            return Err("Too many entries in this directory".into());
        }
        entries.push(Node {
            path: dir.join(name),
            kind,
            depth,
        });
    }
    Ok(sorted(entries))
}

pub(super) fn read_on(
    link: &HostLink,
    root: &Path,
    path: &Path,
) -> Result<Vec<SourceLine>, String> {
    let Bounded::Within(bytes) =
        read_bounded_on(link, root, path).map_err(|error| error.to_string())?
    else {
        return Err("File exceeds 1 MiB".into());
    };
    decode(path, &bytes).map_err(|e| e.to_string())
}

pub(super) fn read_bounded_on(
    link: &HostLink,
    root: &Path,
    relative: &Path,
) -> io::Result<Bounded> {
    if link.is_local() {
        return read_bounded(root, relative);
    }
    if !link.is_ready() {
        return Err(io::Error::other("Remote project disconnected"));
    }
    let file =
        crate::runtime::files::checked_file(link, root, relative).map_err(io::Error::other)?;
    let bytes = link
        .read_range(&file, 0, MAX_BYTES + 1)
        .map_err(io::Error::other)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Ok(Bounded::TooLarge);
    }
    Ok(Bounded::Within(bytes))
}
