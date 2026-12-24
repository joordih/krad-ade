use super::super::{language::FixState, Model, Problem};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    ui::widgets::{hair, heading, label, strip, BODY, MUTED, SUB},
    State,
};
use rune::{col, El, FocusGroupAxis, ScrollSpec};

const PANEL_KEY: &str = "editor-quick-fix";
const CLOSE_KEY: &str = "editor-quick-fix-close";
const OFFERS_KEY: &str = "editor-quick-fix-offers";
const STATUS_KEY: &str = "editor-quick-fix-status";
const TITLE: &str = "Quick fix";
const CLOSE: &str = "Back to problems";
const OFFERS: &str = "Suggested fixes";
const ASKING: &str = "Asking the language server for fixes…";
const NONE_FOUND: &str = "No quick fixes for this problem";
const DRAFT_NOTE: &str = "Changes the unsaved draft only";
const ROW_HEIGHT: f32 = 26.;
const BUTTON_HEIGHT: f32 = 24.;

pub(super) fn ask_button(index: usize, problem: &Problem) -> El {
    strip(6.)
        .key(format!("editor-problem-fix-{index}"))
        .label(format!("{TITLE}: {}", problem.message))
        .role("button")
        .focusable(true)
        .h(BUTTON_HEIGHT)
        .px(8.)
        .radius(6.)
        .hover_fill(hair())
        .child(label(TITLE, 12., SUB))
        .on_press(move |s: &mut State| s.home.editor.ask_fix(index))
}

fn offer_button(choice: usize, title: &str) -> El {
    strip(8.)
        .key(format!("editor-quick-fix-{choice}"))
        .label(title)
        .description(DRAFT_NOTE)
        .role("button")
        .focusable(true)
        .h(ROW_HEIGHT)
        .px(8.)
        .radius(6.)
        .hover_fill(hair())
        .child(
            label(title, 12.5, BODY)
                .grow(1.)
                .min_w(0.)
                .shrink()
                .truncate(),
        )
        .on_press(move |s: &mut State| {
            let home = &mut s.home;
            home.editor.choose_fix(choice, &mut home.drafts);
        })
}

fn status(text: &str) -> El {
    label(text, 12.5, MUTED)
        .key(STATUS_KEY)
        .role("status")
        .wrap()
        .px(8.)
        .py(4.)
}

fn body(state: &FixState) -> El {
    match state {
        FixState::Opening(_) => status("Checking the file before applying the fix…"),
        FixState::Asking => status(ASKING),
        FixState::Offered(offers) if offers.is_empty() => status(NONE_FOUND),
        FixState::Offered(offers) => offers.iter().enumerate().fold(
            col()
                .key(OFFERS_KEY)
                .label(OFFERS)
                .role("list")
                .focus_group()
                .focus_group_axis(FocusGroupAxis::Vertical)
                .gap(2.),
            |list, (choice, offer)| list.child(offer_button(choice, &offer.title)),
        ),
        FixState::Applied(title) => status(&format!(
            "Applied \u{201c}{title}\u{201d} to the draft. Save the file to keep it."
        )),
        FixState::Failed(reason) => status(&format!("The language server failed: {reason}")),
        FixState::Refused(refused) => status(&refused.to_string()),
    }
}

pub(super) fn panel(m: &Model) -> Option<El> {
    let fixing = m.language.fixing()?;
    let close = strip(6.)
        .key(CLOSE_KEY)
        .label(CLOSE)
        .role("button")
        .focusable(true)
        .h(BUTTON_HEIGHT)
        .px(8.)
        .radius(6.)
        .hover_fill(hair())
        .help(CLOSE)
        .child(crate::ui::tokens::icon(
            Mark::new(Glyph::ChevronLeft, "M9.5 3.5 5 8l4.5 4.5"),
            16.,
            SUB,
        ))
        .on_press(|s: &mut State| s.home.editor.dismiss_fix());
    let header = strip(8.)
        .h(ROW_HEIGHT)
        .child(close)
        .child(heading(TITLE, 12.5));
    Some(
        col()
            .key(PANEL_KEY)
            .label(TITLE)
            .role("group")
            .grow(1.)
            .min_h(0.)
            .px(8.)
            .py(4.)
            .gap(4.)
            .scroll(ScrollSpec::default())
            .child(header)
            .child(label(&fixing.problem.message, 12.5, SUB).wrap())
            .child(body(&fixing.state)),
    )
}
