use chrono::{DateTime, Local};
use gpui_kit::{div, px, rgb, AnyElement, Context, IntoElement, ParentElement, Styled};
use krad_domain::{TerminalId, RESUME_PROMPT};
use krad_protocol::ChatCommand;
use std::time::SystemTime;

use super::super::EnvironmentShell;
use crate::components::{Button, ButtonVariant};
use crate::theme::{Palette, LINE_XS, SPACE_2, TEXT_XS};

const WAIT_TEXT: &str = "Plan limit reached. Sends";
const AT_TEXT: &str = "at";
const SAME_DAY_FORMAT: &str = "%H:%M";
const OTHER_DAY_FORMAT: &str = "%a %H:%M";
const CANCEL_PREFIX: &str = "surface-quota-cancel";
const CANCEL_LABEL: &str = "Cancel";

fn resume_time_text(resume_at: SystemTime) -> String {
    let at = DateTime::<Local>::from(resume_at);
    let format = if at.date_naive() == Local::now().date_naive() {
        SAME_DAY_FORMAT
    } else {
        OTHER_DAY_FORMAT
    };
    at.format(format).to_string()
}

fn wait_text(resume_at: SystemTime) -> String {
    format!(
        "{WAIT_TEXT} \u{201c}{RESUME_PROMPT}\u{201d} {AT_TEXT} {}.",
        resume_time_text(resume_at)
    )
}

impl EnvironmentShell {
    pub(super) fn cancel_quota_wait(&mut self, id: TerminalId) {
        let place = self.chat_place();
        self.post_runtime_chat(&place, id, |chat| ChatCommand::CancelQuotaWait { chat });
    }

    pub(super) fn quota_wait_row(
        id: TerminalId,
        resume_at: SystemTime,
        pal: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(SPACE_2))
            .text_size(px(TEXT_XS))
            .line_height(px(LINE_XS))
            .text_color(rgb(pal.text_muted))
            .child(wait_text(resume_at))
            .child(
                Button::new((CANCEL_PREFIX, id.as_u64()))
                    .label(CANCEL_LABEL)
                    .small()
                    .variant(ButtonVariant::Ghost)
                    .on_click(cx.listener(move |this: &mut Self, _, _, _| {
                        this.cancel_quota_wait(id);
                    })),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_names_the_message_it_will_send() {
        let text = wait_text(SystemTime::now());
        assert!(text.starts_with(WAIT_TEXT));
        assert!(text.contains(RESUME_PROMPT));
    }
}
