use super::{files, git, Kind, Node, SourceLine};
use crate::{runtime::bridge::files::Project, ui::Load};
use krad_domain::{GroupGit, PatchStatus};
use krad_host::HostLink;
use rune::Tx;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
};

#[cfg(debug_assertions)]
mod sample;
mod view;
pub(crate) use view::view;

type Listed = Vec<(PathBuf, Result<Vec<Node>, String>)>;

struct Source {
    path: PathBuf,
    lines: Vec<SourceLine>,
}

#[derive(Default)]
pub(crate) struct Browser {
    scope: Option<(Project, HostLink)>,
    git: Option<Arc<GroupGit>>,
    statuses: HashMap<PathBuf, PatchStatus>,
    folders: HashMap<PathBuf, Vec<Node>>,
    open: HashSet<PathBuf>,
    rows: Vec<Node>,
    version: u64,
    listing: Load<Listed>,
    problem: Option<String>,
    is_stale: bool,
    selected: Option<PathBuf>,
    reading: Load<Vec<SourceLine>>,
    source: Option<Source>,
    is_browsing: bool,
}

fn depth(dir: &Path) -> u16 {
    u16::try_from(dir.components().count()).unwrap_or(u16::MAX)
}

impl Browser {
    pub(crate) fn refresh(&mut self) {
        self.is_stale = true;
    }

    pub(crate) fn poll(
        &mut self,
        scope: Option<(Project, HostLink)>,
        read: Option<&Arc<GroupGit>>,
        tx: &mut Tx,
    ) -> bool {
        let Some(scope) = scope else {
            return false;
        };
        let mut changed = false;
        if self.scope.as_ref() != Some(&scope) {
            *self = Self {
                scope: Some(scope),
                ..Self::default()
            };
            changed = true;
        }
        changed |= self.follow_git(read);
        changed |= self.listing.poll(tx);
        if let Load::Ready(listed) = &mut self.listing {
            let listed = std::mem::take(listed);
            self.listing = Load::Idle;
            self.keep(listed);
        }
        changed |= self.reading.poll(tx);
        if let Load::Ready(lines) = &mut self.reading {
            let lines = std::mem::take(lines);
            self.reading = Load::Idle;
            self.source = self.selected.clone().map(|path| Source { path, lines });
        }
        self.request(tx) | changed
    }

    fn follow_git(&mut self, read: Option<&Arc<GroupGit>>) -> bool {
        let is_same = match (&self.git, read) {
            (Some(kept), Some(read)) => Arc::ptr_eq(kept, read),
            (None, None) => true,
            _ => false,
        };
        if is_same {
            return false;
        }
        self.is_stale |= self.git.is_some();
        self.git = read.cloned();
        self.statuses = self
            .git
            .as_ref()
            .zip(self.scope.as_ref())
            .and_then(|(git, (project, _))| {
                let folder = project.root.strip_prefix(&git.repo_root).ok()?;
                Some(git::statuses(git, folder))
            })
            .unwrap_or_default();
        true
    }

    fn request(&mut self, tx: &mut Tx) -> bool {
        if matches!(self.listing, Load::Pending(_)) {
            return false;
        }
        let is_stale = std::mem::take(&mut self.is_stale);
        if is_stale {
            self.problem = None;
        }
        let wanted: Vec<PathBuf> = std::iter::once(PathBuf::new())
            .filter(|_| self.problem.is_none())
            .chain(self.open.iter().cloned())
            .filter(|dir| is_stale || !self.folders.contains_key(dir))
            .collect();
        if is_stale {
            self.read_selected();
        }
        let Some((project, link)) = self.scope.clone().filter(|_| !wanted.is_empty()) else {
            return is_stale;
        };
        self.listing.start(move || {
            Ok(wanted
                .into_iter()
                .map(|dir| {
                    let nodes = files::list_on(&link, &project.root, &dir, depth(&dir));
                    (dir, nodes)
                })
                .collect())
        });
        self.listing.poll(tx);
        true
    }

    fn keep(&mut self, listed: Listed) {
        for (dir, nodes) in listed {
            match nodes {
                Ok(nodes) => {
                    self.folders.insert(dir, nodes);
                }
                Err(problem) if dir.as_os_str().is_empty() => {
                    self.folders.clear();
                    self.problem = Some(problem);
                }
                Err(_) => {
                    self.folders.remove(&dir);
                    self.open.remove(&dir);
                }
            }
        }
        self.arrange();
    }

    fn arrange(&mut self) {
        let mut rows = Vec::new();
        self.collect(Path::new(""), &mut rows);
        self.rows = rows;
        self.version += 1;
    }

    fn collect(&self, dir: &Path, rows: &mut Vec<Node>) {
        for node in self.folders.get(dir).into_iter().flatten() {
            let mut node = node.clone();
            let is_open = node.kind != Kind::File && self.open.contains(&node.path);
            if is_open {
                node.kind = Kind::Open;
            }
            let path = node.path.clone();
            rows.push(node);
            if is_open {
                self.collect(&path, rows);
            }
        }
    }

    fn toggle(&mut self, dir: &Path) {
        if !self.open.remove(dir) {
            self.open.insert(dir.to_owned());
        }
        self.arrange();
    }

    fn select(&mut self, path: PathBuf) {
        self.is_browsing = false;
        self.selected = Some(path);
        self.read_selected();
    }

    fn read_selected(&mut self) {
        let Some(((project, link), path)) = self.scope.clone().zip(self.selected.clone()) else {
            return;
        };
        self.reading
            .start(move || files::read_on(&link, &project.root, &path));
    }

    fn shown(&self) -> Result<&[SourceLine], &str> {
        if let Load::Failed(problem) = &self.reading {
            return Err(problem);
        }
        match &self.source {
            Some(source) if self.selected.as_ref() == Some(&source.path) => Ok(&source.lines),
            _ => Err(view::OPENING),
        }
    }
}
