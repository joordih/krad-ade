use super::{
    format::ci_summary,
    replies::{COMPOSER_BORDER, DISABLED_FILL},
    Action, Model, COMMENT_CARD_BG, OVERVIEW_MAX_WIDTH, PRIMARY_FILL,
};
use crate::{
    ui::field::growing,
    ui::widgets::{c, dot, font, hair, heading, label, space, strip, DARK, MUTED, WHITE},
    State,
};
use krad_domain::review::MergeRequest;
use krad_protocol::{Fetched, RequestRef, ReviewWrite};
use rune::{col, el, row, text_input, El, ScrollSpec};

const COMMENT_HEIGHT: f32 = 52.;

fn stats_row(model: &Model, mr: &MergeRequest, open_threads: usize) -> El {
    let (ci_text, ci_color) = ci_summary(model.pipeline_status(mr));
    let (approved, required) = model.approval_counts(mr.iid);
    let approvals = if required > 0 {
        format!("{approved} of {required} approvals")
    } else if approved == 1 {
        "1 approval".to_owned()
    } else {
        format!("{approved} approvals")
    };
    let threads = if open_threads == 1 {
        "1 open thread".to_owned()
    } else {
        format!("{open_threads} open threads")
    };
    strip(24.)
        .child(
            strip(6.)
                .child(dot(ci_color))
                .child(label(ci_text, 13., MUTED)),
        )
        .child(label(&approvals, 13., MUTED))
        .child(label(&threads, 13., MUTED))
}

fn comment_composer(model: &Model, request_ref: Option<RequestRef>) -> El {
    let can_submit = model.writable()
        && request_ref.is_some()
        && !model.draft.comment.text.trim().is_empty()
        && model.busy.is_none();
    let input = growing(
        text_input(&model.draft.comment, font(13., 400.))
            .key("live-review-comment-input")
            .label("Review comment")
            .placeholder("Write a review comment…", c(MUTED))
            .color(c(WHITE))
            .on_edit(|s: &mut State| &mut s.home.review.draft.comment),
        COMMENT_HEIGHT,
        0.,
    );
    let mut submit = row()
        .key("live-review-comment-submit")
        .label("Comment")
        .role("button")
        .h(28.)
        .px(12.)
        .radius(6.)
        .center()
        .fill(c(if can_submit {
            PRIMARY_FILL
        } else {
            DISABLED_FILL
        }))
        .child(heading("Comment", 13.).color(c(if can_submit { DARK } else { MUTED })));
    if can_submit {
        submit = submit.focusable(true).on_press(move |s: &mut State| {
            let body = s.home.review.draft.comment.text.trim().to_owned();
            if body.is_empty() {
                return;
            }
            let review = &s.home.review;
            if !review.writable() || review.busy.is_some() {
                return;
            }
            if let Some(request) = request_ref.clone().filter(|r| review.is_current(r)) {
                s.home.review.queue(Action::Write {
                    request,
                    write: ReviewWrite::Comment { body },
                });
            }
        });
    }
    col().pt(14.).child(el().h(1.).fill(hair()).mb(14.)).child(
        col()
            .padding(12.)
            .gap(8.)
            .radius(8.)
            .fill(c(COMMENT_CARD_BG))
            .border(1., crate::ui::theme::overlay(COMPOSER_BORDER))
            .child(input)
            .child(
                strip(8.)
                    .child(label("Posts to the merge request timeline", 12., MUTED))
                    .child(space())
                    .child(submit),
            ),
    )
}

pub(super) fn view(model: &Model, mr: &MergeRequest) -> El {
    let request_ref = model.request_ref_for(mr.iid);
    let open_threads = model.open_thread_count();
    let mut body = col()
        .w_full()
        .max_w(OVERVIEW_MAX_WIDTH)
        .px(24.)
        .py(20.)
        .gap(18.)
        .child(super::description(
            mr.description.as_deref().unwrap_or_default(),
        ))
        .child(stats_row(model, mr, open_threads));

    match model.active_detail().map(|detail| &detail.discussions) {
        Some(Fetched::Ready(discussions)) => {
            let mut rendered = 0_usize;
            for (index, discussion) in discussions.iter().enumerate() {
                if let Some(card) = super::thread::card(model, index, discussion) {
                    body = body.child(card);
                    rendered += 1;
                }
            }
            if rendered == 0 {
                body = body.child(el().h(1.).fill(hair())).child(label(
                    "No discussions yet.",
                    13.,
                    MUTED,
                ));
            }
        }
        Some(Fetched::Failed(message)) => {
            body = body
                .child(el().h(1.).fill(hair()))
                .child(label(message, 13., MUTED));
        }
        None => {
            body = body.child(el().h(1.).fill(hair())).child(label(
                "Loading discussions…",
                13.,
                MUTED,
            ));
        }
    }

    body = body.child(comment_composer(model, request_ref));

    col()
        .grow(1.)
        .min_h(0.)
        .scroll(ScrollSpec::default())
        .child(body)
}
