use crate::{
    runtime::profile::{Environment, Group},
    shell::{Load, Model},
};
use krad_store::FoldedProjects;
use rune::Tx;

#[derive(Default)]
pub(in crate::shell) struct Folds {
    enabled: bool,
    projects: FoldedProjects,
    kept: Option<FoldedProjects>,
    saved: Load<FoldedProjects>,
    write: Load<()>,
}

impl Folds {
    pub(in crate::shell) fn problem(&self) -> Option<&str> {
        match &self.write {
            Load::Failed(message) => Some(message),
            _ => None,
        }
    }

    pub(super) fn is_folded(&self, env: &Environment, group: &Group) -> bool {
        group
            .id
            .is_some_and(|id| self.projects.contains(&env.id, id))
    }
}

impl Model {
    pub(crate) fn remember_folds(&mut self) {
        self.folds.enabled = true;
        self.folds
            .saved
            .start(|| Ok(krad_store::read_folded_projects()));
    }

    pub(in crate::shell) fn poll_folds(&mut self, tx: &mut Tx) -> bool {
        let folds = &mut self.folds;
        if !folds.enabled {
            return false;
        }
        let changed = folds.saved.poll(tx) | folds.write.poll(tx);
        if let Load::Ready(saved) = std::mem::take(&mut folds.saved) {
            folds.kept = Some(saved.clone());
            folds.projects = saved;
            return true;
        }
        if matches!(folds.write, Load::Pending(_))
            || folds
                .kept
                .as_ref()
                .is_none_or(|kept| *kept == folds.projects)
        {
            return changed;
        }
        let now = folds.projects.clone();
        folds.kept = Some(now.clone());
        folds.write = Load::Idle;
        folds.write.start(move || {
            krad_store::write_folded_projects(&now)
                .map_err(|error| format!("Could not save the folded projects: {error}"))
        });
        changed
    }

    pub(super) fn toggle_project(&mut self, index: usize) {
        let is_folded = self
            .environment()
            .and_then(|env| Some(self.folds.is_folded(env, env.groups.get(index)?)));
        match is_folded {
            Some(true) => self.unfold_project(index),
            Some(false) => self.fold_project(index),
            None => {}
        }
    }

    fn fold_project(&mut self, index: usize) {
        if let Some((workspace, id)) = self.project_key(index) {
            self.folds.projects.fold(&workspace, id);
        }
    }

    pub(in crate::shell) fn unfold_project(&mut self, index: usize) {
        if let Some((workspace, id)) = self.project_key(index) {
            self.folds.projects.unfold(&workspace, id);
        }
    }

    fn project_key(&self, index: usize) -> Option<(String, krad_domain::GroupId)> {
        let env = self.environment()?;
        Some((env.id.clone(), env.groups.get(index)?.id?))
    }
}
