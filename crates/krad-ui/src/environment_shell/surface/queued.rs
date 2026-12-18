use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    div, px, rgb, AnyElement, Context, Div, ElementId, InteractiveElement, IntoElement,
    ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled,
};
use krad_domain::{Prompt, TerminalId, TextScale};

use super::super::chat::question_bubble;
use super::super::EnvironmentShell;
use super::mentions::sent_mentions;
use super::shown_images::ShownImages;
use super::structured::StructuredChat;
use super::ChatView;
use crate::theme::{palette, Palette, LINE_2XS, SPACE_1, SPACE_1_5, TEXT_2XS};

const PENDING_OPACITY: f32 = 0.6;
const PENDING_BUBBLE_PREFIX: &str = "surface-pending-question";
const QUEUED_LABEL: &str = "Queued";
const SEND_NOW_LABEL: &str = "Send now";
const SEND_NOW_PREFIX: &str = "surface-send-now";
const CANCEL_LABEL: &str = "Cancel";
const CANCEL_PREFIX: &str = "surface-cancel";

impl ChatView {
    fn runtime_queued(&self) -> &[Prompt] {
        self.chat
            .structured()
            .map_or(&[], |structured| structured.runtime_queued())
    }

    pub(super) fn pending_len(&self) -> usize {
        self.runtime_queued().len()
    }

    pub(super) fn pending(&self, index: usize) -> Option<&Prompt> {
        self.runtime_queued().get(index)
    }

    pub(super) fn sends_now(&self) -> bool {
        self.chat
            .structured()
            .is_some_and(StructuredChat::runtime_sends_now)
    }

    pub(super) fn show_queued(&mut self, prompt: Prompt) {
        if let Some(structured) = self.chat.structured_mut() {
            structured.show_queued(prompt);
        }
    }
}

fn queued_action(
    prefix: &str,
    id: TerminalId,
    index: u64,
    label: &'static str,
    pal: &Palette,
) -> Stateful<Div> {
    let key = format!("{prefix}-{}-{index}", id.as_u64());
    div()
        .id(ElementId::Name(SharedString::from(key)))
        .cursor_pointer()
        .text_color(rgb(pal.text_default))
        .hover(|style| style.text_color(rgb(pal.text_strong)))
        .child(label)
}

impl EnvironmentShell {
    pub(super) fn pending_bubble(
        id: TerminalId,
        (index, prompt): (usize, &Prompt),
        sends_now: bool,
        images: &ShownImages,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pal = palette(cx);
        let raw = u64::try_from(index).unwrap_or(u64::MAX);
        div()
            .flex()
            .flex_col()
            .items_end()
            .gap(px(SPACE_1))
            .opacity(PENDING_OPACITY)
            .when(!prompt.text.is_empty(), |bubble| {
                bubble.child(question_bubble(
                    ElementId::Name(
                        format!("{PENDING_BUBBLE_PREFIX}-{}-{raw}", id.as_u64()).into(),
                    ),
                    &prompt.text,
                    false,
                    TextScale::DEFAULT,
                    pal,
                    cx,
                ))
            })
            .children(sent_mentions(&prompt.mentions, images, pal, cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(SPACE_1_5))
                    .text_size(px(TEXT_2XS))
                    .line_height(px(LINE_2XS))
                    .text_color(rgb(pal.text_muted))
                    .child(QUEUED_LABEL)
                    .when(sends_now, |row| {
                        row.child(
                            queued_action(SEND_NOW_PREFIX, id, raw, SEND_NOW_LABEL, pal).on_click(
                                cx.listener(move |this: &mut Self, _, _, cx| {
                                    this.send_queued_now(id, index, cx);
                                }),
                            ),
                        )
                    })
                    .child(
                        queued_action(CANCEL_PREFIX, id, raw, CANCEL_LABEL, pal).on_click(
                            cx.listener(move |this: &mut Self, _, _, cx| {
                                this.cancel_queued(id, index, cx);
                            }),
                        ),
                    ),
            )
            .into_any_element()
    }
}
