use super::{
    empty::{self, left_header, sign_in_prompt},
    tab_bar, Action, Layout, Model, Tab, CARD_HEIGHT, DIFF_ADD_BAR, DIFF_ADD_BG, DIFF_DEL_BG, GAP,
    OVERVIEW_MAX_WIDTH,
};
use crate::{
    runtime::profile::{Group, Review},
    ui::widgets::{
        c, clipped_panel as panel, dot, font, hair, heading, label, mono, selection,
        sized_button as button, space, strip, ACTIVE, BODY, GOLD, GREEN, MUTED, RED, SUB, WHITE,
    },
    State,
};
use krad_domain::{AnchorState, DiffComment, DiffSide};
use rune::{col, el, row, El, ScrollSpec};
use std::{collections::BTreeSet, path::Path};

const HASH_LENGTH: usize = 8;

fn baseline(review: &Review) -> &str {
    review.changes.as_ref().map_or("No baseline", |changes| {
        changes
            .baseline
            .as_str()
            .get(..HASH_LENGTH)
            .unwrap_or(changes.baseline.as_str())
    })
}

fn local_sessions_panel(model: &Model, group: &Group, selected: usize, layout: Layout) -> El {
    let header = left_header(&format!("Local reviews · {}", group.name));
    let mut list = col()
        .grow(1.)
        .min_h(0.)
        .scroll(ScrollSpec::default())
        .px(8.)
        .gap(GAP)
        .child(
            selection(
                "review-selection",
                selected,
                [8., 0.],
                [0., CARD_HEIGHT + GAP],
                [layout.list - 16., CARD_HEIGHT],
            )
            .radius(8.),
        );
    for (index, review) in group.reviews.iter().enumerate() {
        let ink = if index == selected { WHITE } else { SUB };
        let stale = review
            .comments
            .iter()
            .any(|comment| comment.state == AnchorState::Stale);
        let status_dot = if stale { GOLD } else { GREEN };
        let title = strip(8.)
            .child(
                label(&review.title, 14., ink)
                    .grow(1.)
                    .min_w(0.)
                    .shrink()
                    .truncate(),
            )
            .child(dot(status_dot));
        let meta = strip(8.)
            .child(mono(baseline(review), 12., MUTED))
            .child(space())
            .child(label(
                &format!("{} comments", review.comments.len()),
                12.,
                MUTED,
            ));
        list = list.child(
            col()
                .key(format!("review-session-{index}"))
                .focusable(true)
                .label(&review.title)
                .h(CARD_HEIGHT)
                .padding(10.)
                .gap(4.)
                .radius(8.)
                .hover_fill(hair())
                .child(title)
                .child(meta)
                .on_press(move |s: &mut State| {
                    s.home.review.select_local(index);
                }),
        );
    }
    let mut left = panel()
        .w(layout.list)
        .child(header.key("live-review-local-header"));
    if let Some(prompt) = sign_in_prompt(model) {
        left = left.child(prompt);
    }
    left.child(list.key("live-review-local-list"))
}

fn local_header(review: &Review, offline: bool) -> El {
    let mut meta = strip(8.).child(label("Saved session", 13., MUTED));
    if let Some(changes) = &review.changes {
        meta = meta
            .child(label("·", 13., MUTED))
            .child(label("Baseline", 13., MUTED))
            .child(mono(baseline(review), 13., SUB))
            .child(label("·", 13., MUTED))
            .child(label(
                &format!("{} reviewed hunks", changes.reviewed.len()),
                13.,
                MUTED,
            ));
    }
    let connect = if offline {
        label("Read only", 12., MUTED)
    } else {
        button("Connect code host", 32., 12., false)
            .key("live-review-connect")
            .focusable(true)
            .on_press(|s: &mut State| s.home.review.queue(Action::Connect))
    };
    row()
        .pt(18.)
        .px(24.)
        .gap(16.)
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(6.)
                .child(heading(&review.title, 16.).font(font(16., 600.)).wrap())
                .child(row().scroll_x().child(meta)),
        )
        .child(connect)
}

fn comment_row(index: usize, comment: &DiffComment, folded: bool, show_excerpt: bool) -> El {
    let quote = &comment.quote;
    let path = quote.anchor.path.display();
    let span = quote.span;
    let location = if span.first == span.last {
        format!("{path}:{}", span.first)
    } else {
        format!("{path}:{}–{}", span.first, span.last)
    };
    let mut header = strip(8.).mt(14.).child(
        mono(&location, 12., SUB)
            .grow(1.)
            .min_w(0.)
            .clip_rounded(0.),
    );
    if comment.state == AnchorState::Stale {
        header = header.child(label("Outdated", 12., GOLD));
    }
    let action = if folded { "Show" } else { "Resolve" };
    header = header.child(
        row()
            .key(format!("review-fold-{index}"))
            .label(action)
            .focusable(true)
            .h(26.)
            .px(8.)
            .center()
            .hover_fill(hair())
            .radius(6.)
            .child(label(action, 13., SUB))
            .on_press(move |s: &mut State| {
                let folded = &mut s.home.review.local_folded;
                if !folded.remove(&index) {
                    folded.insert(index);
                }
            }),
    );
    let mut body = col()
        .key(format!("review-comment-{index}"))
        .child(el().h(1.).fill(hair()))
        .child(header);
    if folded {
        return body;
    }
    if show_excerpt {
        let (bg, bar, color) = match span.side {
            DiffSide::New => (DIFF_ADD_BG, DIFF_ADD_BAR, GREEN),
            DiffSide::Old => (DIFF_DEL_BG, RED, RED),
        };
        let mut excerpt = col().py(8.).clip_rounded(0.);
        for (number, line) in (span.first..).zip(&quote.excerpt) {
            excerpt = excerpt.child(
                row()
                    .min_h(22.)
                    .fill(c(bg))
                    .child(el().w(2.).h(22.).fill(c(bar)))
                    .child(mono(&number.to_string(), 12., color).ml(12.).w(42.))
                    .child(mono(line, 12., WHITE).min_w(0.).grow(1.).wrap()),
            );
        }
        body = body.child(excerpt);
    }
    body.child(label(&comment.text, 14., BODY).wrap().pt(8.))
}

fn local_discussion(model: &Model, review: &Review, file: Option<&Path>) -> El {
    let mut inner = col()
        .w_full()
        .max_w(OVERVIEW_MAX_WIDTH)
        .px(24.)
        .py(20.)
        .gap(18.);
    if review.comments.is_empty() {
        let message = if model.tab == Tab::Overview {
            "No saved review comments"
        } else {
            "No saved excerpts for this session"
        };
        inner = inner.child(label(message, 13., MUTED));
    } else {
        for (index, comment) in review.comments.iter().enumerate() {
            if file.is_none_or(|path| path == comment.quote.anchor.path) {
                inner = inner.child(comment_row(
                    index,
                    comment,
                    model.local_folded.contains(&index),
                    file.is_some(),
                ));
            }
        }
    }
    col()
        .grow(1.)
        .min_w(0.)
        .min_h(0.)
        .scroll(ScrollSpec::default())
        .child(inner)
}

fn local_changes(model: &Model, review: &Review, paths: &BTreeSet<&Path>, layout: Layout) -> El {
    let Some(&selected) = paths
        .iter()
        .nth(model.selected_file)
        .or_else(|| paths.first())
    else {
        return local_discussion(model, review, None);
    };
    let mut files = layout.file_list();
    for (index, path) in paths.iter().enumerate() {
        let current = *path == selected;
        let name = path.to_string_lossy();
        let mut file = strip(8.)
            .key(format!("review-file-{index}"))
            .focusable(true)
            .h(28.)
            .radius(6.)
            .px(8.)
            .hover_fill(hair())
            .child(
                label(&name, 13., if current { WHITE } else { SUB })
                    .min_w(0.)
                    .grow(1.)
                    .shrink()
                    .truncate(),
            )
            .on_press(move |s: &mut State| s.home.review.selected_file = index);
        if current {
            file = file.fill(c(ACTIVE));
        }
        files = files.child(layout.file(file));
    }
    layout.diff(files, local_discussion(model, review, Some(selected)))
}

pub(super) fn view_local(model: &Model, group: &Group, layout: Layout) -> El {
    let selected = if model.local_selected < group.reviews.len() {
        model.local_selected
    } else {
        0
    };
    let Some(review) = group.reviews.get(selected) else {
        return empty::view(model, group, layout);
    };
    let paths: BTreeSet<_> = review
        .comments
        .iter()
        .map(|comment| comment.quote.anchor.path.as_path())
        .collect();
    let face = match model.tab {
        Tab::Overview => local_discussion(model, review, None),
        Tab::Changes => local_changes(model, review, &paths, layout),
        Tab::Pipeline => col().grow(1.).px(24.).py(20.).child(label(
            "Connect a code host to inspect CI pipelines.",
            13.,
            MUTED,
        )),
        Tab::Commits => col().grow(1.).px(24.).py(20.).child(label(
            "Connect a code host to inspect merge request commits.",
            13.,
            MUTED,
        )),
    };
    let main = panel()
        .grow(1.)
        .min_w(0.)
        .child(local_header(review, model.offline))
        .child(tab_bar(
            model.tab,
            review.comments.len().to_string(),
            paths.len().to_string(),
            String::new(),
        ))
        .child(el().key("live-review-local-divider").h(1.).fill(hair()))
        .child(face.key(format!("live-review-local-face-{:?}", model.tab)));
    layout.panels(
        model,
        || local_sessions_panel(model, group, selected, layout),
        main,
    )
}
