use super::{
    format::{avatar_initial, avatar_tint, position_label},
    replies, Action, Model, Tab,
};
use crate::{
    ui::widgets::{c, font, hair, heading, label, mono, space, strip, BODY, MUTED, SUB},
    State,
};
use krad_domain::review::{Discussion, NotePosition};
use krad_protocol::{Fetched, ReviewWrite};
use rune::{col, el, row, Curve, Easing, El, Tx};

const FOLD_OPACITY_SECONDS: f32 = 0.14;

fn location(model: &Model, pos: &NotePosition, id: &str) -> El {
    let text = position_label(pos);
    let path = mono(&text, 12., MUTED).min_w(0.).shrink().truncate();
    if model.tab == Tab::Changes {
        return path;
    }
    let Some(Fetched::Ready(files)) = model.active_detail().map(|d| &d.changes) else {
        return path;
    };
    let Some(file) = files
        .iter()
        .position(|change| super::changes::note_matches_change(pos, change))
    else {
        return path;
    };
    let key = format!("live-review-thread-{id}");
    row()
        .key(format!("review-jump-{id}"))
        .min_w(0.)
        .shrink()
        .px(5.)
        .h(26.)
        .center_y()
        .radius(5.)
        .hover_fill(hair())
        .role("button")
        .label(format!("View {text} in changes"))
        .focusable(true)
        .child(path)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            let review = &mut s.home.review;
            review.selected_file = file;
            review.tab = Tab::Changes;
            tx.scroll_into_view_in("review-files", format!("live-review-file-{file}"));
            tx.scroll_into_view_in(format!("live-review-diff-{file}"), key.clone());
        })
}

fn toggle(model: &Model, index: usize, discussion: &Discussion, folded: bool) -> Option<El> {
    let resolved = discussion.is_resolved();
    let pending = model.resolved_local.contains(&discussion.id.0);
    if pending {
        return Some(label(
            if model.write_pending() || model.busy.is_some() {
                "Resolving…"
            } else {
                "Resolved"
            },
            12.,
            MUTED,
        ));
    }
    let request = model.request_ref_for(model.selected_iid?)?;
    if !resolved
        && (!discussion.is_resolvable()
            || !model.writable()
            || model.busy.is_some()
            || model.write_pending())
    {
        return None;
    }
    let id = discussion.id.clone();
    let text = if !resolved {
        "Resolve"
    } else if folded {
        "Show resolved"
    } else {
        "Hide resolved"
    };
    Some(
        row()
            .key(format!("live-review-thread-toggle-{index}"))
            .role("button")
            .label(text)
            .focusable(true)
            .h(26.)
            .px(8.)
            .center()
            .hover_fill(hair())
            .radius(6.)
            .on_press(move |s: &mut State| {
                let m = &mut s.home.review;
                if !m.is_current(&request) {
                    return;
                }
                if resolved {
                    if !m.expanded_threads.remove(&id.0) {
                        m.expanded_threads.insert(id.0.clone());
                    }
                } else if m.writable()
                    && m.busy.is_none()
                    && !m.write_pending()
                    && m.resolved_local.insert(id.0.clone())
                {
                    m.queue(Action::Write {
                        request: request.clone(),
                        write: ReviewWrite::Resolve {
                            discussion: id.clone(),
                        },
                    });
                }
            })
            .child(label(text, 13., SUB)),
    )
}

fn reply_button(index: usize, discussion: &Discussion) -> El {
    let discussion_id = discussion.id.clone();
    row()
        .key(format!("live-review-thread-reply-{index}"))
        .label("Reply")
        .role("button")
        .focusable(true)
        .h(26.)
        .px(8.)
        .center()
        .hover_fill(hair())
        .radius(6.)
        .on_press(move |s: &mut State| s.home.review.start_reply(discussion_id.clone()))
        .child(label("Reply", 13., SUB))
}

pub(super) fn card(model: &Model, index: usize, discussion: &Discussion) -> Option<El> {
    let mut notes = discussion.notes.iter().filter(|n| !n.system);
    let first = notes.next()?;
    let request_ref = model
        .selected_iid
        .and_then(|iid| model.request_ref_for(iid));
    let shut =
        model.is_discussion_shut(discussion) && !model.expanded_threads.contains(&discussion.id.0);
    let can_reply = model.can_reply(discussion);
    let replying = can_reply && model.reply_open(&discussion.id);
    let who = super::text::author_label(&first.author);
    let initial = avatar_initial(who);
    let tint = avatar_tint(who);
    let mut head = strip(8.)
        .mt(14.)
        .child(
            row()
                .center()
                .size(20., 20.)
                .fill(c(tint))
                .radius(10.)
                .child(heading(&initial, 11.).font(font(11., 600.))),
        )
        .child(heading(who, 13.));
    if let Some(pos) = &first.position {
        head = head.child(location(model, pos, &discussion.id.0));
    }
    head = head.child(space());
    if can_reply && !replying {
        head = head.child(reply_button(index, discussion));
    }
    if let Some(control) = toggle(model, index, discussion, shut) {
        head = head.child(control);
    }

    let mut message = col()
        .key("message")
        .animated_height_auto(!shut, crate::ui::motion::FOLD)
        .opacity(if shut { 0. } else { 1. })
        .opacity_motion(Curve::tween(FOLD_OPACITY_SECONDS, Easing::LINEAR))
        .clip_rounded(0.)
        .pl(28.)
        .pt(8.)
        .gap(8.)
        .child(super::text::body(&first.body, 14., BODY));
    for reply in notes {
        message = message.child(super::text::reply(reply, 13.));
    }
    if replying {
        message = message.child(replies::composer(
            index,
            &model.draft.reply,
            model.busy.is_some(),
            request_ref,
        ));
    }

    Some(
        col()
            .key(format!("live-review-thread-{}", discussion.id.0))
            .child(el().h(1.).fill(hair()))
            .child(head)
            .child(message),
    )
}

#[cfg(test)]
#[path = "../../../tests/flows/review_threads.rs"]
mod tests;
