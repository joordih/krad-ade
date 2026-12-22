use super::{
    format::{
        change_badge, change_delta, file_display_name, parse_diff_lines, DiffLineKind, DiffRow,
        INLINE_CODE_COLOR,
    },
    Layout, Model, COMMENT_CARD_BG, DIFF_ADD_BAR, DIFF_ADD_BG, DIFF_DEL_BG, DIFF_HUNK_BG,
};
use crate::{
    ui::widgets::{c, hair, label, mono, strip, ACTIVE, GREEN, MUTED, RED, SUB, WHITE},
    State,
};
use krad_domain::review::{Change, Discussion, NotePosition};
use krad_protocol::Fetched;
use rune::{col, el, El, ScrollSpec};
use std::collections::HashMap;

pub(super) fn note_matches_change(position: &NotePosition, change: &Change) -> bool {
    let matches_new = position
        .new_path
        .as_deref()
        .is_some_and(|path| path == change.new_path || path == change.old_path);
    let matches_old = position
        .old_path
        .as_deref()
        .is_some_and(|path| path == change.old_path || path == change.new_path);
    matches_new || matches_old
}

fn diff_row_el(row: &DiffRow) -> El {
    let (bg, bar, num_color, code_color) = match row.kind {
        DiffLineKind::Add => (DIFF_ADD_BG, DIFF_ADD_BAR, GREEN, WHITE),
        DiffLineKind::Delete => (DIFF_DEL_BG, RED, RED, WHITE),
        DiffLineKind::Hunk => (DIFF_HUNK_BG, DIFF_HUNK_BG, MUTED, INLINE_CODE_COLOR),
        DiffLineKind::Context => (crate::ui::SURFACE, crate::ui::SURFACE, MUTED, SUB),
    };
    let number = row
        .display_line
        .map_or_else(String::new, |line| line.to_string());
    rune::row()
        .min_h(22.)
        .fill(c(bg))
        .child(el().w(2.).h(22.).fill(c(bar)))
        .child(mono(&number, 12.5, num_color).ml(16.).w(44.))
        .child(mono(&row.text, 12.5, code_color).min_w(0.).grow(1.).wrap())
}

fn file_list(changes: &[Change], selected: usize, layout: Layout) -> El {
    let mut list = layout.file_list();
    for (index, change) in changes.iter().enumerate() {
        let active = index == selected;
        let (mark, mark_color) = change_badge(change);
        let name = file_display_name(change);
        let delta = change_delta(&change.diff);
        let row_el = strip(8.)
            .key(format!("live-review-file-{index}"))
            .label(name)
            .focusable(true)
            .h(28.)
            .px(8.)
            .radius(6.)
            .fill(c(if active { ACTIVE } else { crate::ui::SURFACE }))
            .hover_fill(hair())
            .on_press(move |s: &mut State| s.home.review.selected_file = index)
            .child(label(mark, 12., mark_color).w(12.))
            .child(
                label(name, 13., if active { WHITE } else { SUB })
                    .grow(1.)
                    .min_w(0.)
                    .shrink()
                    .truncate(),
            )
            .child(mono(&delta, 11.5, MUTED));
        list = list.child(layout.file(row_el));
    }
    list
}

fn diff_panel(model: &Model, change: &Change, discussions: &[Discussion]) -> El {
    let rows = parse_diff_lines(&change.diff);
    let mut lines = HashMap::new();
    for (index, row) in rows.iter().enumerate() {
        if let Some(line) = row.new_line {
            lines.insert((true, line), index);
        }
        if let Some(line) = row.old_line {
            lines.insert((false, line), index);
        }
    }
    let mut cards = HashMap::<usize, Vec<El>>::new();
    for (index, discussion) in discussions.iter().enumerate() {
        let Some(pos) = discussion
            .notes
            .iter()
            .filter(|n| !n.system)
            .filter_map(|n| n.position.as_ref())
            .find(|pos| note_matches_change(pos, change))
        else {
            continue;
        };
        let anchor = pos
            .new_line
            .map(|line| (true, line))
            .or_else(|| pos.old_line.map(|line| (false, line)));
        let at = anchor
            .and_then(|key| lines.get(&key).copied())
            .unwrap_or(rows.len());
        if let Some(card) = super::thread::card(model, index, discussion) {
            cards.entry(at).or_default().push(
                card.ml(32.)
                    .mr(12.)
                    .my(6.)
                    .px(12.)
                    .pb(10.)
                    .radius(8.)
                    .fill(c(COMMENT_CARD_BG)),
            );
        }
    }
    let mut view = col()
        .grow(1.)
        .min_w(0.)
        .min_h(0.)
        .scroll(ScrollSpec::default())
        .pt(8.)
        .pb(20.);
    if rows.is_empty() {
        view = view.child(label("No diff preview available for this file.", 13., MUTED).px(20.));
    }
    for (index, diff_row) in rows.iter().enumerate() {
        view = view.child(diff_row_el(diff_row));
        for card in cards.remove(&index).unwrap_or_default() {
            view = view.child(card);
        }
    }
    for card in cards.remove(&rows.len()).unwrap_or_default() {
        view = view.child(card);
    }
    view
}

pub(super) fn view(model: &Model, layout: Layout) -> El {
    let Some(detail) = model.active_detail() else {
        return col()
            .grow(1.)
            .px(24.)
            .py(20.)
            .child(label("Loading changed files…", 13., MUTED));
    };
    let changes = match &detail.changes {
        Fetched::Ready(changes) => changes,
        Fetched::Failed(message) => {
            return col()
                .grow(1.)
                .px(24.)
                .py(20.)
                .child(label(message, 13., RED).wrap());
        }
    };
    if changes.is_empty() {
        return col().grow(1.).px(24.).py(20.).child(label(
            "No changed files in this merge request.",
            13.,
            MUTED,
        ));
    }
    let selected = if model.selected_file < changes.len() {
        model.selected_file
    } else {
        0
    };
    let discussions = match &detail.discussions {
        Fetched::Ready(list) => list.as_slice(),
        Fetched::Failed(_) => &[],
    };
    layout.diff(
        file_list(changes, selected, layout),
        diff_panel(model, &changes[selected], discussions)
            .key(format!("live-review-diff-{selected}")),
    )
}
