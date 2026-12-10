use gpui_kit::{
    div, px, rgb, AnyElement, Context, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled,
};
use krad_domain::{TerminalId, ToolCall, WrittenArtifacts};

use super::super::EnvironmentShell;
use super::ArtifactVersion;
use crate::components::{icon, IconName};
use crate::theme::{
    level_fill, palette, SurfaceLevel, ICON_SM, LINE_SM, RADIUS_MD, SPACE_2, SPACE_3, TEXT_SM,
    TEXT_XS,
};

const CARD_PREFIX: &str = "artifact-card";
const ARTIFACT_LABEL: &str = "Artifact";
const OPEN_HINT: &str = "Open";
const LABEL_SEPARATOR: &str = " · v";

impl EnvironmentShell {
    pub(in crate::environment_shell) fn written_artifacts(
        &self,
        id: TerminalId,
    ) -> Option<&WrittenArtifacts> {
        self.live(&self.chat_place())?
            .data
            .nodes
            .iter()
            .find(|node| node.id == id)
            .map(|node| &node.written_artifacts)
    }

    pub(in crate::environment_shell) fn artifact_card(
        id: TerminalId,
        call: Option<&ToolCall>,
        written: ArtifactVersion,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pal = palette(cx);
        let summary = call
            .map(|call| call.summary.clone())
            .filter(|summary| !summary.is_empty());
        let title = summary.clone().unwrap_or_else(|| ARTIFACT_LABEL.to_owned());
        let tab_title = summary.unwrap_or_else(|| written.artifact.as_str().to_owned());
        let label = format!(
            "{}{LABEL_SEPARATOR}{}",
            written.artifact.as_str(),
            written.version
        );
        div()
            .id(ElementId::Name(SharedString::from(format!(
                "{CARD_PREFIX}-{}-{}-{}",
                id.as_u64(),
                written.artifact.as_str(),
                written.version
            ))))
            .flex()
            .items_center()
            .gap(px(SPACE_2))
            .px(px(SPACE_3))
            .py(px(SPACE_2))
            .rounded(px(RADIUS_MD))
            .bg(level_fill(SurfaceLevel::Pane, pal.bg_panel, cx))
            .cursor_pointer()
            .hover(|style| style.bg(pal.bg_hover))
            .text_size(px(TEXT_SM))
            .line_height(px(LINE_SM))
            .child(icon(IconName::Layers, ICON_SM, pal.text_muted))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(pal.text_default))
                            .truncate()
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(TEXT_XS))
                            .text_color(rgb(pal.text_muted))
                            .child(label),
                    ),
            )
            .child(
                div()
                    .text_size(px(TEXT_XS))
                    .text_color(rgb(pal.text_muted))
                    .child(OPEN_HINT),
            )
            .on_click(cx.listener(move |this: &mut Self, _, _, cx| {
                let place = this.chat_place();
                this.open_artifact(&place, id, &written, &tab_title, cx);
            }))
            .into_any_element()
    }
}
