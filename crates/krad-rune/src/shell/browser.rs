use super::Model;
use crate::Page;
use rune::Tx;

impl Model {
    pub(super) fn browsing_files(&self) -> bool {
        self.page == Page::Session && self.detail.files_open()
    }

    pub(super) fn poll_browser(&mut self, tx: &mut Tx) -> bool {
        if !self.browsing_files() {
            return false;
        }
        let scope = self.project_files();
        let read = scope
            .as_ref()
            .and_then(|(project, _)| self.bridge.project_git(&project.environment, &project.root));
        self.browser.poll(scope, read, tx)
    }

    #[cfg(debug_assertions)]
    pub(crate) fn snapshot_browser(&mut self) {
        if let super::Load::Ready(profile) = &mut self.profile {
            for group in profile
                .environments
                .iter_mut()
                .flat_map(|env| &mut env.groups)
            {
                group.root = "/project".into();
            }
        }
        if let Some(scope) = self.project_files() {
            *self.browser = crate::features::editor::browse::Browser::sample(scope);
        }
    }
}

#[cfg(test)]
mod tests;
