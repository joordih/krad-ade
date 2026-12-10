use gpui_kit::{
    div, px, rgb, AnyElement, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled,
};
use krad_domain::{EnvironmentName, TerminalId};

use super::super::EnvironmentShell;
use super::{ArtifactKey, ArtifactLoad, ReadyArtifact};
use crate::components::{Button, ButtonVariant, EmptyState, IconName};
use crate::theme::{palette, LINE_SM, LINE_XS, SPACE_1_5, SPACE_2, SPACE_3, TEXT_SM, TEXT_XS};

const LOADING_TITLE: &str = "Opening the artifact…";
const FAILED_TITLE: &str = "Can't show this artifact";
const VERSION_PREFIX: &str = "artifact-version";
const VERSION_MARK: &str = "v";

fn version_label(version: u64) -> String {
    format!("{VERSION_MARK}{version}")
}

fn version_button(
    key: &ArtifactKey,
    shown: u64,
    version: u64,
    cx: &mut Context<EnvironmentShell>,
) -> Button {
    let key = key.clone();
    Button::new(SharedString::from(format!(
        "{VERSION_PREFIX}-{}-{}-{version}",
        key.environment.as_str(),
        key.terminal.as_u64()
    )))
    .label(version_label(version))
    .small()
    .variant(if version == shown {
        ButtonVariant::Secondary
    } else {
        ButtonVariant::Ghost
    })
    .on_click(cx.listener(move |this: &mut EnvironmentShell, _, _, cx| {
        this.show_artifact_version(&key, version, cx);
    }))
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
        let pal = palette(cx);
        let versions = (ready.versions.len() > 1).then(|| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(SPACE_1_5))
                .children(
                    ready
                        .versions
                        .iter()
                        .map(|version| version_button(key, ready.version, *version, cx)),
                )
        });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .items_center()
                    .gap(px(SPACE_2))
                    .px(px(SPACE_3))
                    .py(px(SPACE_2))
                    .border_b_1()
                    .border_color(pal.divider)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(TEXT_SM))
                                    .line_height(px(LINE_SM))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(pal.text_strong))
                                    .child(ready.title.clone()),
                            )
                            .children(ready.description.as_ref().map(|description| {
                                div()
                                    .truncate()
                                    .text_size(px(TEXT_XS))
                                    .line_height(px(LINE_XS))
                                    .text_color(rgb(pal.text_muted))
                                    .child(description.clone())
                            })),
                    )
                    .children(versions),
            )
            .child(div().flex_1().min_h_0().child(ready.surface.clone()))
            .into_any_element()
    }
}
