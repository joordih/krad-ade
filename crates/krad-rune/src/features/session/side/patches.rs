use super::{changes, Group, Session};
use crate::ui::Load;
use krad_host::HostLink;
use krad_repo::SessionIndex;
use rune::Tx;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

// Git can return the physical path while the editor keeps the user's project
// spelling (for example /private/var and /var on macOS).
struct ProjectRoot {
    opened: PathBuf,
    prefix: PathBuf,
}

type Listing = (Arc<SessionIndex>, Box<changes::Model>, Option<ProjectRoot>);

#[derive(Default)]
pub(super) struct Reader {
    index: Load<Listing>,
    project: Option<ProjectRoot>,
    source: Option<Arc<SessionIndex>>,
    selected: Option<PathBuf>,
    detail: Load<changes::PreparedDetail>,
    failed: bool,
}

impl Reader {
    #[cfg(debug_assertions)]
    pub(super) fn pause(&mut self) {
        self.failed = true;
    }

    pub(super) fn baseline(&self) -> Option<&krad_domain::GitObjectId> {
        Some(&self.source.as_ref()?.base)
    }

    pub(super) fn relative_file(&self, root: &Path, path: &Path) -> Option<PathBuf> {
        let project = self
            .project
            .as_ref()
            .filter(|project| project.opened == root)?;
        path.strip_prefix(&project.prefix).ok().map(Path::to_owned)
    }

    pub(super) fn loaded(&self) -> bool {
        self.source.is_some() || self.failed
    }

    pub(super) fn poll(
        &mut self,
        model: &mut changes::Model,
        link: &HostLink,
        group: &Group,
        session: &Session,
        tx: &mut Tx,
    ) -> bool {
        if self.failed || self.source.is_some() {
            return self.poll_detail(model, link, tx);
        }
        let Some(id) = session.id else { return false };
        if matches!(self.index, Load::Idle) {
            let link = link.clone();
            let root = group.root.clone();
            let baseline = group
                .reviews
                .iter()
                .find(|r| r.session == Some(id))
                .and_then(|r| r.changes.as_ref())
                .map(|c| c.baseline.clone());
            let selection = model.selection();
            self.index.start(move || {
                let physical = if link.is_local() {
                    link.canonicalize(&root)
                        .map_err(|error| error.to_string())?
                } else {
                    crate::runtime::files::checked_path(&link, &root, std::path::Path::new(""))?
                };
                let mut index = SessionIndex::paths_only(&link, &root, baseline.as_ref())
                    .map_err(|e| e.to_string())?;
                let files = std::mem::take(&mut index.files);
                let mut listing = changes::Model::restore(selection);
                listing.set_patches(Ok(files));
                let repo = if link.is_local() && !physical.starts_with(&index.repo) {
                    link.canonicalize(&index.repo)
                        .map_err(|error| error.to_string())?
                } else {
                    index.repo.clone()
                };
                let project = physical.strip_prefix(repo).ok().map(|prefix| ProjectRoot {
                    opened: root,
                    prefix: prefix.to_owned(),
                });
                Ok((Arc::new(index), Box::new(listing), project))
            });
        }
        self.poll_index(model, tx)
    }
    fn poll_detail(&mut self, model: &mut changes::Model, link: &HostLink, tx: &mut Tx) -> bool {
        if self.failed {
            return false;
        }
        if let Some(source) = &self.source {
            let Some(path) = model.requested_path() else {
                return false;
            };
            if self.selected.as_deref() != Some(path) {
                if matches!(self.detail, Load::Pending(_)) && !self.detail.poll(tx) {
                    return false;
                }
                let source = Arc::clone(source);
                let path = path.to_owned();
                self.selected = Some(path.clone());
                model.loading_detail();
                let link = link.clone();
                self.detail.start(move || {
                    krad_repo::session_file(&link, &source, &path)
                        .map(changes::PreparedDetail::from)
                        .map_err(|e| e.to_string())
                });
            }
            self.detail.poll(tx);
            let result = match &mut self.detail {
                Load::Pending(_) | Load::Idle => return false,
                ready => match std::mem::take(ready) {
                    Load::Ready(file) => Ok(file),
                    Load::Failed(message) => Err(message),
                    _ => return false,
                },
            };
            if let Some(path) = self.selected.take() {
                model.install_detail(&path, result);
            }
            return true;
        }
        false
    }
    fn poll_index(&mut self, model: &mut changes::Model, tx: &mut Tx) -> bool {
        self.index.poll(tx);
        if matches!(self.index, Load::Pending(_)) {
            return false;
        }
        match std::mem::take(&mut self.index) {
            Load::Ready((index, listing, project)) => {
                self.project = project;
                let inside = self.project.as_ref().map(|project| project.prefix.clone());
                model.replace(*listing, inside);
                self.source = Some(index);
                tx.wake_after(std::time::Duration::ZERO);
            }
            Load::Failed(message) => {
                model.set_patches(Err(message));
                self.failed = true;
            }
            _ => return false,
        }
        true
    }
}

#[derive(Default)]
pub(crate) struct Comparison {
    pub(crate) changes: changes::Model,
    reader: Reader,
}

impl Comparison {
    pub(crate) fn start(&mut self, root: PathBuf, base: Option<PathBuf>, file: Option<PathBuf>) {
        *self = Self::default();
        self.reader.index.start(move || {
            let mut index = match base {
                Some(base) => SessionIndex::variant_paths(&HostLink::Local, &base, &root),
                None => SessionIndex::paths_only(&HostLink::Local, &root, None),
            }
            .map_err(|error| error.to_string())?;
            let files = std::mem::take(&mut index.files);
            if file
                .as_ref()
                .is_some_and(|path| !files.iter().any(|f| f.path == *path))
            {
                return Err(
                    "This file is no longer in the diff. Refresh to see the remaining changes."
                        .into(),
                );
            }
            Ok((
                Arc::new(index),
                Box::new(changes::Model::from_paths(files, file)),
                None,
            ))
        });
    }

    pub(crate) fn poll(&mut self, tx: &mut Tx) -> bool {
        if self.reader.loaded() {
            self.reader
                .poll_detail(&mut self.changes, &HostLink::Local, tx)
        } else {
            self.reader.poll_index(&mut self.changes, tx)
        }
    }

    pub(crate) fn view(&self, width: f32) -> rune::El {
        changes::view(&self.changes, None, &[], width)
    }
}
