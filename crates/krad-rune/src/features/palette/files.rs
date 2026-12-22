use super::{Action, Entry};
use crate::runtime::bridge::files::Project as Workspace;
use krad_host::HostLink;
use std::{
    collections::VecDeque,
    ffi::OsStr,
    fs, io,
    ops::ControlFlow,
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, Receiver, TryRecvError},
        Arc,
    },
};

pub(crate) const GROUP: &str = "Files";
const MAX_FILES: usize = 20_000;
const MAX_VISITED: usize = 100_000;
const MAX_DEPTH: u16 = 24;
const MAX_HITS: usize = 40;
const SKIPPED_FOLDERS: [&str; 2] = ["target", "node_modules"];
const SCAN_THREAD: &str = "palette-files";
const SEPARATOR: &str = "/";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileTarget {
    pub(crate) project: Workspace,
    pub(crate) relative: PathBuf,
}

#[derive(Clone)]
struct Indexed {
    relative: PathBuf,
    shown: String,
    lower: String,
    name_start: usize,
}

impl From<PathBuf> for Indexed {
    fn from(relative: PathBuf) -> Self {
        let shown = relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join(SEPARATOR);
        let lower = shown.to_lowercase();
        let name_start = lower.rfind(SEPARATOR).map_or(0, |at| at + SEPARATOR.len());
        Self {
            relative,
            shown,
            lower,
            name_start,
        }
    }
}

impl Indexed {
    fn name(&self) -> &str {
        self.shown
            .rsplit_once(SEPARATOR)
            .map_or(self.shown.as_str(), |(_, name)| name)
    }

    fn folder(&self) -> &str {
        self.shown
            .rsplit_once(SEPARATOR)
            .map_or("", |(folder, _)| folder)
    }

    fn tier(&self, needle: &str) -> Option<u8> {
        let name = &self.lower[self.name_start..];
        if name == needle {
            Some(0)
        } else if name.starts_with(needle) {
            Some(1)
        } else if name.contains(needle) {
            Some(2)
        } else if self.lower.contains(needle) {
            Some(3)
        } else {
            in_order(&self.lower, needle).then_some(4)
        }
    }
}

fn in_order(haystack: &str, needle: &str) -> bool {
    let mut rest = haystack.chars();
    needle
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .all(|wanted| rest.any(|ch| ch == wanted))
}

struct Query {
    needle: String,
    reply: mpsc::Sender<Vec<Indexed>>,
}

fn rank(files: &[Indexed], needle: &str) -> Vec<Indexed> {
    let mut ranked: Vec<_> = files
        .iter()
        .enumerate()
        .filter_map(|(index, file)| {
            file.tier(needle)
                .map(|tier| (tier, file.lower.len(), index))
        })
        .collect();
    if ranked.len() > MAX_HITS {
        ranked.select_nth_unstable(MAX_HITS);
        ranked.truncate(MAX_HITS);
    }
    ranked.sort_unstable();
    ranked
        .into_iter()
        .map(|(_, _, index)| files[index].clone())
        .collect()
}

#[derive(Default)]
pub(crate) struct Index {
    scope: Option<(Workspace, HostLink)>,
    queries: Option<mpsc::Sender<Query>>,
    pending: Option<Receiver<Vec<Indexed>>>,
    lifetime: Arc<()>,
    pub(super) failed: bool,
    hits: Vec<Indexed>,
}

impl Index {
    pub(crate) fn track(&mut self, scope: Option<(Workspace, HostLink)>) -> bool {
        if self.scope == scope {
            return false;
        }
        *self = Self::default();
        let Some((project, link)) = scope else {
            return true;
        };
        let root = project.root.clone();
        self.scope = Some((project, link.clone()));
        let (sender, receiver) = mpsc::channel::<Query>();
        let owner = Arc::downgrade(&self.lifetime);
        let spawned = std::thread::Builder::new()
            .name(SCAN_THREAD.into())
            .spawn(move || {
                let cancelled = || owner.strong_count() == 0;
                let Ok(paths) = paths_on(&link, &root, cancelled) else {
                    return;
                };
                let files: Vec<_> = paths
                    .into_iter()
                    .take_while(|_| !cancelled())
                    .map(Indexed::from)
                    .collect();
                while let Ok(first) = receiver.recv() {
                    let query = receiver.try_iter().last().unwrap_or(first);
                    if cancelled() {
                        return;
                    }
                    let _ = query.reply.send(rank(&files, &query.needle));
                }
            });
        self.failed = spawned.is_err();
        self.queries = spawned.is_ok().then_some(sender);
        true
    }

    pub(crate) fn update(&mut self, query: &str) {
        self.pending = None;
        self.hits.clear();
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return;
        }
        if let Some(sender) = &self.queries {
            let (reply, receiver) = mpsc::channel();
            if sender.send(Query { needle, reply }).is_ok() {
                self.pending = Some(receiver);
            } else {
                self.failed = true;
            }
        }
    }

    pub(crate) fn poll(&mut self) -> bool {
        let Some(receiver) = &self.pending else {
            return false;
        };
        self.hits = match receiver.try_recv() {
            Ok(found) => found,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                self.failed = true;
                Vec::new()
            }
        };
        self.pending = None;
        true
    }

    pub(crate) fn indexing(&self) -> bool {
        self.pending.is_some()
    }

    pub(crate) fn entries(&self) -> impl Iterator<Item = Entry> + '_ {
        self.scope.iter().flat_map(|(project, _)| {
            self.hits.iter().map(move |file| Entry {
                marks: Vec::new(),
                group: GROUP,
                badge: None,
                title: file.name().to_owned(),
                subtitle: file.folder().to_owned(),
                shortcut: "",
                action: Action::Open(FileTarget {
                    project: project.clone(),
                    relative: file.relative.clone(),
                }),
            })
        })
    }
}

fn allowed(path: &Path) -> bool {
    let mut parts = path.components().peekable();
    if parts.peek().is_none() {
        return false;
    }
    let mut depth = 0;
    while let Some(part) = parts.next() {
        let std::path::Component::Normal(name) = part else {
            return false;
        };
        if depth > MAX_DEPTH
            || skipped(name, parts.peek().is_some())
            || name.to_string_lossy().contains(['\\', '\0'])
        {
            return false;
        }
        depth += 1;
    }
    true
}

fn paths_on(
    link: &HostLink,
    root: &Path,
    cancelled: impl Fn() -> bool,
) -> io::Result<Vec<PathBuf>> {
    if link.is_local() {
        return walk(root, cancelled);
    }
    if cancelled() || !link.is_ready() {
        return Ok(Vec::new());
    }
    crate::runtime::files::checked_path(link, root, Path::new("")).map_err(io::Error::other)?;
    if cancelled() {
        return Ok(Vec::new());
    }

    let mut files = std::collections::BTreeSet::new();
    let mut visited = 0;
    krad_repo::visit_project_files(link, root, |path| {
        if cancelled() || visited >= MAX_VISITED {
            return ControlFlow::Break(());
        }
        visited += 1;
        if allowed(&path) {
            files.insert(path);
        }
        if files.len() == MAX_FILES {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })
    .map_err(io::Error::other)?;
    Ok(files.into_iter().collect())
}

fn skipped(name: &OsStr, folder: bool) -> bool {
    let name = name.to_string_lossy();
    name.starts_with('.') || (folder && SKIPPED_FOLDERS.contains(&name.as_ref()))
}

#[cfg(test)]
fn scan(root: &Path) -> io::Result<Vec<PathBuf>> {
    walk(root, || false)
}

fn walk(root: &Path, cancelled: impl Fn() -> bool) -> io::Result<Vec<PathBuf>> {
    if !root.is_absolute() {
        return Err(io::Error::other("Select a local project"));
    }
    let base = root.canonicalize()?;
    let mut files = Vec::new();
    let mut visited = 0;
    let mut folders = VecDeque::from([(PathBuf::new(), 0_u16)]);
    'walk: while let Some((folder, depth)) = folders.pop_front() {
        if cancelled() {
            return Ok(Vec::new());
        }
        let Ok(listing) = fs::read_dir(base.join(&folder)) else {
            continue;
        };
        for entry in listing.flatten() {
            if cancelled() {
                return Ok(Vec::new());
            }
            visited += 1;
            if visited > MAX_VISITED {
                break 'walk;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name();
            if skipped(&name, kind.is_dir()) {
                continue;
            }
            let relative = folder.join(name);
            if kind.is_dir() && depth < MAX_DEPTH {
                folders.push_back((relative, depth + 1));
            } else if kind.is_file() {
                files.push(relative);
                if files.len() >= MAX_FILES {
                    break 'walk;
                }
            }
        }
    }
    files.sort();
    Ok(files)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    const WAIT: Duration = Duration::from_secs(5);
    const STEP: Duration = Duration::from_millis(5);

    pub(crate) struct Project(pub(crate) PathBuf);

    impl Project {
        pub(crate) fn scope(&self) -> (Workspace, HostLink) {
            (
                Workspace {
                    environment: String::new(),
                    host: krad_domain::Host::Local,
                    root: self.0.clone(),
                },
                HostLink::Local,
            )
        }

        pub(crate) fn new(name: &str, files: &[&str]) -> io::Result<Self> {
            let root = std::env::temp_dir()
                .join(format!("krad-rune-palette-{name}-{}", std::process::id()));
            let project = Self(root);
            if project.0.exists() {
                fs::remove_dir_all(&project.0)?;
            }
            for file in files {
                let path = project.0.join(file);
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(path, "fn main() {}\n")?;
            }
            Ok(project)
        }
    }

    impl Drop for Project {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    pub(crate) fn wait_for(index: &mut Index) {
        let started = Instant::now();
        while index.indexing() && started.elapsed() < WAIT {
            index.poll();
            std::thread::sleep(STEP);
        }
        assert!(!index.indexing(), "the scan did not finish");
    }

    fn relatives(index: &Index) -> Vec<String> {
        index
            .entries()
            .map(|entry| match entry.action {
                Action::Open(target) => target.relative.to_string_lossy().replace('\\', "/"),
                Action::Run(_) | Action::Message(..) | Action::Note(_) => String::new(),
            })
            .collect()
    }

    #[test]
    fn scan_lists_project_files_but_skips_hidden_build_and_dependency_folders() -> io::Result<()> {
        let project = Project::new(
            "scan",
            &[
                "Cargo.toml",
                "src/main.rs",
                "src/palette/files.rs",
                ".git/HEAD",
                ".env",
                "target/debug/out.rs",
                "web/node_modules/pkg/index.js",
                "docs/target.md",
            ],
        )?;
        let found: Vec<String> = scan(&project.0)?
            .iter()
            .map(|path| path.to_string_lossy().replace('\\', "/"))
            .collect();
        assert_eq!(
            found,
            [
                "Cargo.toml",
                "docs/target.md",
                "src/main.rs",
                "src/palette/files.rs"
            ]
        );
        assert!(scan(Path::new("relative/project")).is_err());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn scan_does_not_follow_symbolic_links_out_of_the_project() -> io::Result<()> {
        let outside = Project::new("outside", &["secret.txt"])?;
        let project = Project::new("links", &["src/lib.rs"])?;
        std::os::unix::fs::symlink(&outside.0, project.0.join("escape"))?;
        std::os::unix::fs::symlink(outside.0.join("secret.txt"), project.0.join("leak.txt"))?;
        assert_eq!(scan(&project.0)?, [PathBuf::from("src").join("lib.rs")]);
        Ok(())
    }

    #[test]
    fn index_scans_in_the_background_and_ranks_names_before_paths() -> io::Result<()> {
        let project = Project::new(
            "rank",
            &[
                "src/main.rs",
                "src/domain/main_menu.rs",
                "crates/mainframe/lib.rs",
                "src/remain.rs",
                "assets/m-a-i-n.txt",
            ],
        )?;
        let mut index = Index::default();
        index.track(Some(project.scope()));
        index.update("main.rs");
        assert!(index.indexing());
        wait_for(&mut index);
        assert_eq!(
            relatives(&index),
            [
                "src/main.rs",
                "src/remain.rs",
                "crates/mainframe/lib.rs",
                "src/domain/main_menu.rs",
            ]
        );

        index.update("MAIN");
        wait_for(&mut index);
        assert_eq!(
            relatives(&index),
            [
                "src/main.rs",
                "src/domain/main_menu.rs",
                "src/remain.rs",
                "crates/mainframe/lib.rs",
                "assets/m-a-i-n.txt",
            ]
        );
        assert_eq!(
            index
                .entries()
                .next()
                .map(|first| (first.group, first.title, first.subtitle)),
            Some((GROUP, "main.rs".to_owned(), "src".to_owned()))
        );

        index.update("   ");
        assert_eq!(index.entries().count(), 0);
        Ok(())
    }

    #[test]
    fn index_keeps_hits_bounded_and_rescans_only_when_stale_or_moved() -> io::Result<()> {
        let names: Vec<String> = (0..=MAX_HITS)
            .map(|n| format!("src/file_{n:02}.rs"))
            .collect();
        let paths: Vec<&str> = names.iter().map(String::as_str).collect();
        let project = Project::new("bounded", &paths)?;
        let mut index = Index::default();
        index.track(Some(project.scope()));
        index.update("file");
        wait_for(&mut index);
        assert_eq!(index.entries().count(), MAX_HITS);

        index.track(Some(project.scope()));
        assert!(!index.indexing());
        index.track(None);
        index.track(Some(project.scope()));
        index.update("file");
        assert!(index.indexing());
        wait_for(&mut index);

        index.track(None);
        assert!(!index.indexing());
        index.update("file");
        assert_eq!(index.entries().count(), 0);
        Ok(())
    }

    #[test]
    fn rapid_queries_and_project_changes_drop_superseded_hits() -> io::Result<()> {
        let first = Project::new("earlier", &["first.rs", "second.rs"])?;
        let next = Project::new("later", &["third.rs"])?;
        let mut index = Index::default();
        index.track(Some(first.scope()));
        index.update("first");
        index.update("second");
        wait_for(&mut index);
        assert_eq!(relatives(&index), ["second.rs"]);
        index.update("first");
        assert_eq!(index.entries().count(), 0);
        index.track(Some(next.scope()));
        index.update("rs");
        wait_for(&mut index);
        assert_eq!(relatives(&index), ["third.rs"]);
        index.update("third");
        index.track(None);
        assert!(!index.poll());
        assert_eq!(index.entries().count(), 0);
        Ok(())
    }

    #[test]
    fn broad_search_keeps_the_best_forty_even_when_the_exact_name_is_last() {
        let mut files: Vec<_> = (0..MAX_FILES - 1)
            .map(|n| Indexed::from(PathBuf::from(format!("main-{n:05}.rs"))))
            .collect();
        files.push(Indexed::from(PathBuf::from("src/main")));
        let hits = rank(&files, "main");
        assert_eq!(hits.len(), MAX_HITS);
        assert_eq!(hits[0].name(), "main");
        for (n, hit) in hits.iter().skip(1).enumerate() {
            assert_eq!(hit.name(), files[n].name());
        }
    }

    #[test]
    fn remote_names_are_relative_visible_and_within_depth_limits() {
        for invalid in [
            "",
            "../elsewhere",
            "/absolute.rs",
            "src/../file",
            ".hidden",
            "src/.env",
            "a/target/x.rs",
            "node_modules/index.js",
            "folder\\x",
        ] {
            assert!(!allowed(Path::new(invalid)), "{invalid}");
        }
        assert!(allowed(Path::new("src/mod.rs")));
        assert!(allowed(Path::new("src/target")));
        let deep = "src/".repeat(usize::from(MAX_DEPTH) + 1);
        assert!(!allowed(&Path::new(&deep).join("file")));
    }
}
