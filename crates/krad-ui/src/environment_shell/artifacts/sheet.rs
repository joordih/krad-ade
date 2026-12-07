use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    div, px, AnyElement, Context, IntoElement, ParentElement, SharedString, Styled, Window,
};

use super::super::dialog_parts::{sheet_overlay, sheet_panel, sheet_title};
use super::super::EnvironmentShell;
use super::{ArtifactLoad, ReadyArtifact};
use crate::components::{Button, ButtonVariant, EmptyState, IconName};
use crate::theme::{palette, SPACE_1_5, SPACE_2, SPACE_3};

const SHEET_W: f32 = 1_040.0;
const LOADING_TITLE: &str = "Opening the artifact…";
const FAILED_TITLE: &str = "Can't show this artifact";
const BTN_CLOSE: &str = "artifact-close";
const VERSION_PREFIX: &str = "artifact-version";
const VERSION_MARK: &str = "v";
const TITLE_SEPARATOR: &str = " · ";

fn close(this: &mut EnvironmentShell, _: &mut Window, cx: &mut Context<EnvironmentShell>) {
    this.close_artifact(cx);
}

fn version_label(version: u64) -> String {
    format!("{VERSION_MARK}{version}")
}

impl EnvironmentShell {
    pub(in crate::environment_shell) fn artifact_sheet(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let shown = self.artifacts.shown.as_ref()?;
        let pal = palette(cx);
        let (title, body) = match &shown.load {
            ArtifactLoad::Reading => (
                shown.artifact.as_str().to_owned(),
                EmptyState::new(IconName::Loading, LOADING_TITLE, String::new()).into_any_element(),
            ),
            ArtifactLoad::Failed(reason) => (
                shown.artifact.as_str().to_owned(),
                EmptyState::new(IconName::CancelCircle, FAILED_TITLE, reason.clone())
                    .into_any_element(),
            ),
            ArtifactLoad::Ready(ready) => (
                format!(
                    "{}{TITLE_SEPARATOR}{}",
                    ready.title,
                    version_label(ready.version)
                ),
                Self::artifact_body(ready, cx),
            ),
        };
        let sheet = sheet_panel(SHEET_W, pal)
            .h_full()
            .child(sheet_title(title, None, BTN_CLOSE, close, cx))
            .child(body);
        Some(sheet_overlay(sheet, close, cx))
    }

    fn artifact_body(ready: &ReadyArtifact, cx: &mut Context<Self>) -> AnyElement {
        let versions = ready.versions.iter().map(|version| {
            let version = *version;
            Button::new(SharedString::from(format!("{VERSION_PREFIX}-{version}")))
                .label(version_label(version))
                .small()
                .variant(if version == ready.version {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Ghost
                })
                .on_click(cx.listener(move |this: &mut Self, _, _, cx| {
                    this.show_artifact_version(version, cx);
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
