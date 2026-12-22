use super::{ink, label, State, DIM, FG, RAISED, RED, TERM_FONT};
use rune::{col, row, El};

const ADD: &str = "Open terminal";

#[derive(Clone, Copy)]
pub(crate) enum Offer<'a> {
    Ready,
    Pending,
    Failed(&'a str),
}

impl Offer<'_> {
    pub(crate) fn editor_view(self) -> El {
        let (message, tone) = match self {
            Self::Ready | Self::Pending => ("Opening terminal…", DIM),
            Self::Failed(message) => (message, RED),
        };
        col()
            .key("editor-terminal-status")
            .grow(1.)
            .min_h(0.)
            .px(16.)
            .py(8.)
            .child(label(message, 12.5, tone).wrap())
    }

    pub(crate) fn view(self) -> El {
        let mut body = col()
            .key("terminal-offer")
            .grow(1.)
            .min_h(0.)
            .center()
            .gap(10.)
            .px(16.);
        match self {
            Self::Pending => return body.child(label("Adding terminal…", TERM_FONT, DIM)),
            Self::Failed(message) => {
                body = body.child(
                    label(message, TERM_FONT, RED)
                        .role("alert")
                        .wrap()
                        .selectable(true),
                );
            }
            Self::Ready => {}
        }
        body.child(
            row()
                .key("add-terminal")
                .label(ADD)
                .role("button")
                .focusable(true)
                .press_on_return()
                .h(30.)
                .px(12.)
                .radius(6.)
                .center()
                .fill(ink(RAISED))
                .hover_fill(crate::ui::theme::wash().alpha(0.1))
                .child(label(ADD, TERM_FONT, FG))
                .on_press(|s: &mut State| s.home.add_terminal()),
        )
    }
}
