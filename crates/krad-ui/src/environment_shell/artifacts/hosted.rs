use gpui_kit::Context;
use krad_domain::CloudRunnerId;
use krad_protocol::ArtifactChanged;

use super::super::EnvironmentShell;
use super::{follows_artifact, ArtifactKey};

impl EnvironmentShell {
    pub(super) fn close_hosted_artifact(&mut self, key: &ArtifactKey, cx: &mut Context<Self>) {
        if self.artifacts.shown.remove(key).is_some() {
            cx.notify();
        }
    }

    pub(super) fn shown_hosted_artifact_key(&self) -> Option<ArtifactKey> {
        let shown = self.cloud.shown.as_ref()?;
        let place = shown.place();
        self.live(&place)?
            .chats
            .contains_key(&shown.chat.terminal)
            .then(|| ArtifactKey::new(&place, shown.chat.terminal))
    }

    pub(in crate::environment_shell) fn remote_artifact_changed(
        &mut self,
        runner: CloudRunnerId,
        changed: &ArtifactChanged,
        cx: &mut Context<Self>,
    ) {
        let Some(key) = self.shown_hosted_artifact_key() else {
            return;
        };
        if key.place.runner() != Some(runner) {
            return;
        }
        let Some(shown) = self.artifacts.shown.get(&key) else {
            return;
        };
        if follows_artifact(shown, &changed.artifact) {
            self.reload_artifact(&key, None, cx);
        }
    }
}
