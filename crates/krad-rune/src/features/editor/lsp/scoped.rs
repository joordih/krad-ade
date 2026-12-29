use super::{Document, LanguageServers, Life, Load, Target};
use crate::features::editor::toolchains::{self, Search};
use krad_domain::ToolchainScope;
use krad_extensions::{LanguageTools, ServerPlan};
use krad_host::HostLink;
use std::task::Poll;
use std::{collections::HashSet, path::PathBuf};
use std::{path::Path, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Key {
    pub(super) server: ServerPlan,
    pub(super) scope: Option<ToolchainScope>,
}

impl From<ServerPlan> for Key {
    fn from(server: ServerPlan) -> Self {
        Self {
            server,
            scope: None,
        }
    }
}

impl LanguageServers {
    pub(in crate::features::editor) fn toolchain_search(&self) -> Option<Search> {
        let setup = self.setup.as_ref()?;
        let Load::Ready(tools) = &self.tools else {
            return None;
        };
        Some(Search {
            tools: Arc::clone(tools),
            config: setup.config_dir.clone(),
            timeout: setup.timeout,
            link: setup.link.clone(),
        })
    }

    pub(super) fn follow_documents<'a>(
        &mut self,
        tools: &Arc<LanguageTools>,
        root: &Path,
        open: impl Iterator<Item = &'a Path>,
        tx: &mut rune::Tx,
    ) -> bool {
        let wanted: HashSet<&Path> = open.collect();
        self.resolving.retain(|p, _| wanted.contains(p.as_path()));
        let closed: Vec<PathBuf> = self
            .documents
            .keys()
            .filter(|path| !wanted.contains(path.as_path()))
            .cloned()
            .collect();
        let mut changed = false;
        for path in closed {
            changed |= self.close(root, &path);
        }
        for path in wanted {
            if self.documents.contains_key(path) {
                continue;
            }
            let std::task::Poll::Ready(target) = self.resolve_target(tools, root, path, tx) else {
                continue;
            };
            if let Some(target) = &target {
                changed |= self.ensure_server(tools, root, &target.plan);
            }
            self.documents.insert(
                path.to_path_buf(),
                Document {
                    target,
                    life: Life::Closed,
                },
            );
        }
        changed
    }

    fn resolve_target(
        &mut self,
        tools: &Arc<LanguageTools>,
        root: &Path,
        path: &Path,
        tx: &mut rune::Tx,
    ) -> Poll<Option<Target>> {
        let Some(language) = tools.catalog().for_path(path) else {
            return Poll::Ready(None);
        };
        let Some(server) = tools.plan(language) else {
            return Poll::Ready(None);
        };
        let mut plan = Key::from(server);
        if let Some(spec) = tools.server_toolchain(&plan.server) {
            let Some(family) = tools.toolchain_family(&spec.family) else {
                return Poll::Ready(None);
            };
            let job = self.resolving.entry(path.to_owned()).or_default();
            if matches!(job, Load::Idle) {
                let family = family.clone();
                let link = self
                    .setup
                    .as_ref()
                    .map_or(HostLink::Local, |s| s.link.clone());
                let root = root.to_owned();
                let file = path.to_owned();
                job.start(move || toolchains::scope(&link, &family, &root, &file));
            }
            if !job.poll(tx) && matches!(job, Load::Pending(_)) {
                return Poll::Pending;
            }
            if let Some(Load::Ready(scope)) = self.resolving.remove(path) {
                plan.scope = Some(scope);
            }
        }
        Poll::Ready(Some(Target {
            plan,
            language: language.lsp_id().to_owned(),
        }))
    }
}

impl LanguageServers {
    pub(in crate::features::editor) fn restart_scope(&mut self, scope: &ToolchainScope) {
        let keys: Vec<_> = self
            .slots
            .keys()
            .filter(|k| k.scope.as_ref() == Some(scope))
            .cloned()
            .collect();
        for key in keys {
            if let Some(start) = self.slots.remove(&key).and_then(|s| s.start()) {
                self.pending.retain(|p| p.start != start);
            }
            self.abandon_fixes_of(&key);
            self.store.forget_source(&key);
            self.documents
                .retain(|_, doc| !doc.target.as_ref().is_some_and(|t| t.plan == key));
        }
    }
}
