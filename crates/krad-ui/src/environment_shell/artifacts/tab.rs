use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{div, px, AnyElement, Context, IntoElement, ParentElement, SharedString, Styled};
use krad_domain::{EnvironmentName, TerminalId};

use super::super::EnvironmentShell;
use super::{ArtifactKey, ArtifactLoad, ReadyArtifact};
use crate::components::{Button, ButtonVariant, EmptyState, IconName};
use crate::theme::{SPACE_1_5, SPACE_2, SPACE_3};

const LOADING_TITLE: &str = "Opening the artifact…";
const FAILED_TITLE: &str = "Can't show this artifact";
const VERSION_PREFIX: &str = "artifact-version";
const VERSION_MARK: &str = "v";

fn version_label(version: u64) -> String {
    format!("{VERSION_MARK}{version}")
}

impl EnvironmentShell {
    pub(in crate::environment_shell) fn artifact_tab_body(
        &self,
        environment: &EnvironmentName,
        terminal: TerminalId,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = ArtifactKey::new(environment, terminal);
        let Some(shown) = self.artifacts.shown.get(&key) else {
            return EmptyState::new(IconName::Loading, LOADING_TITLE, String::new())
                .into_any_element();
        };
        match &shown.load {
            ArtifactLoad::Reading => {
                EmptyState::new(IconName::Loading, LOADING_TITLE, String::new()).into_any_element()
            }
            ArtifactLoad::Failed(reason) => {
                EmptyState::new(IconName::CancelCircle, FAILED_TITLE, reason.clone())
                    .into_any_element()
            }
            ArtifactLoad::Ready(ready) => Self::ready_artifact(&key, ready, cx),
        }
    }

    fn ready_artifact(
        key: &ArtifactKey,
        ready: &ReadyArtifact,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let versions = ready.versions.iter().map(|version| {
            let version = *version;
            let key = key.clone();
            Button::new(SharedString::from(format!(
                "{VERSION_PREFIX}-{}-{}-{version}",
                key.environment.as_str(),
                key.terminal.as_u64()
            )))
            .label(version_label(version))
            .small()
            .variant(if version == ready.version {
                ButtonVariant::Secondary
            } else {
                ButtonVariant::Ghost
            })
            .on_click(cx.listener(move |this: &mut Self, _, _, cx| {
                this.show_artifact_version(&key, version, cx);
            }))
        });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .when(ready.versions.len() > 1, |body| {
                body.child(
                    div()
                        .flex()
                        .gap(px(SPACE_1_5))
                        .px(px(SPACE_3))
                        .py(px(SPACE_2))
                        .children(versions),
                )
            })
            .child(div().flex_1().min_h_0().child(ready.surface.clone()))
            .into_any_element()
    }
}
