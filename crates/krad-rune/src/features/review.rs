mod answers;
mod changes;
mod details;
mod drafts;
mod empty;
mod format;
mod layout;
use layout::Layout;
mod local;
mod merge;
mod model;
mod operation;
mod overview;
mod replies;
mod text;
mod thread;
pub(crate) use text::description;
#[cfg(test)]
mod tests;

pub(crate) use model::{Action, Model, Tab};
pub(crate) use operation::Target;

use crate::{
    runtime::profile::Group,
    ui::widgets::{
        c, clipped_panel as panel, dot, font, hair, heading, label, mono, selection, space, strip,
        FAINT, GREEN, MUTED, RED, SUB, WHITE,
    },
    State,
};
use format::{ci_dot_color, host_label, relative_age, request_number};
use krad_domain::review::MergeRequest;
use krad_protocol::Fetched;
use rune::{col, el, row, El, Icon, ScrollSpec};

pub(super) const CARD_HEIGHT: f32 = 64.;
pub(super) const TAB_WIDTH: f32 = 116.;
pub(super) const TAB_HEIGHT: f32 = 30.;

pub(super) const OVERVIEW_MAX_WIDTH: f32 = 768.;
pub(super) const GAP: f32 = 2.;
pub(super) const PRIMARY_FILL: u32 = 0xed_e8_e4;
pub(super) const DIFF_ADD_BG: u32 = 0x00_14_01;
pub(super) const DIFF_ADD_BAR: u32 = 0x49_c9_70;
pub(super) const DIFF_DEL_BG: u32 = 0x24_02_00;
pub(super) const DIFF_HUNK_BG: u32 = 0x1a_1a_1a;
pub(super) const COMMENT_CARD_BG: u32 = 0x1f_1f_1f;
pub(super) const FIX_BUTTON_BG: u32 = 0x2a_18_18;

static BRANCH_ARROW: Icon = Icon::svg(
    "live-review-branch-arrow",
    r#"<svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><path d="m6 4 4 4-4 4"/></svg>"#,
);

pub(super) fn tab_bar(
    active: Tab,
    overview_count: String,
    changes_count: String,
    commits_count: String,
) -> El {
    let mut tabs = row().pt(16.).px(20.).pb(12.).gap(GAP).child(selection(
        "live-review-tabs",
        active as usize,
        [20., 16.],
        [TAB_WIDTH + GAP, 0.],
        [TAB_WIDTH, TAB_HEIGHT],
    ));
    let items = [
        (Tab::Overview, "Overview", overview_count),
        (Tab::Changes, "Changes", changes_count),
        (Tab::Pipeline, "Pipeline", String::new()),
        (Tab::Commits, "Commits", commits_count),
    ];
    for (tab, title, count) in items {
        let mut button = row()
            .key(title)
            .label(title)
            .focusable(true)
            .size(TAB_WIDTH, TAB_HEIGHT)
            .radius(6.)
            .center()
            .gap(6.)
            .hover_fill(hair())
            .on_press(move |s: &mut State| s.home.review.tab = tab)
            .child(label(title, 13., if tab == active { WHITE } else { SUB }));
        if !count.is_empty() {
            button = button.child(label(&count, 13., MUTED));
        }
        tabs = tabs.child(button);
    }
    tabs
}

fn remote_list_panel(model: &Model, selected_index: usize, layout: Layout) -> El {
    let subtitle = match &model.project {
        Some(project) => format!("{} · {project}", host_label(model.host)),
        None => host_label(model.host).to_owned(),
    };
    let refresh = row()
        .key("live-review-refresh")
        .label("Refresh")
        .focusable(true)
        .h(24.)
        .px(6.)
        .radius(6.)
        .center()
        .hover_fill(hair())
        .child(label("↻", 13., SUB))
        .on_press(|s: &mut State| s.home.review.queue(Action::RefreshList));
    let header = strip(8.)
        .h(52.)
        .pl(16.)
        .pr(10.)
        .child(heading("Merge requests", 14.))
        .child(
            label(&subtitle, 13., MUTED)
                .min_w(0.)
                .grow(1.)
                .shrink()
                .truncate(),
        )
        .child(refresh);
    let mut list = col()
        .grow(1.)
        .min_h(0.)
        .scroll(ScrollSpec::default())
        .px(8.)
        .gap(GAP)
        .child(
            selection(
                "live-review-selection",
                selected_index,
                [8., 0.],
                [0., CARD_HEIGHT + GAP],
                [layout.list - 16., CARD_HEIGHT],
            )
            .radius(8.),
        );
    for (index, mr) in model.requests.iter().enumerate() {
        let active = index == selected_index;
        let iid = mr.iid;
        let num = request_number(model.host, iid);
        let author = if mr.author.username.is_empty() {
            mr.author.name.as_str()
        } else {
            mr.author.username.as_str()
        };
        let when = relative_age(&mr.updated_at);
        let dot_color = ci_dot_color(model.pipeline_status(mr));
        let first = strip(8.)
            .child(
                label(&mr.title, 14., if active { WHITE } else { SUB })
                    .grow(1.)
                    .min_w(0.)
                    .shrink()
                    .truncate(),
            )
            .child(dot(dot_color));
        let second = strip(8.)
            .child(mono(&num, 12., MUTED))
            .child(label(author, 12., MUTED).min_w(0.).shrink().truncate())
            .child(space())
            .child(label(&when, 12., MUTED));
        list = list.child(
            col()
                .key(format!("live-review-mr-{iid}"))
                .label(&mr.title)
                .focusable(true)
                .h(CARD_HEIGHT)
                .padding(10.)
                .gap(4.)
                .radius(8.)
                .hover_fill(hair())
                .on_press(move |s: &mut State| s.home.review.select_remote(iid))
                .child(first)
                .child(second),
        );
    }
    let mut left = panel()
        .w(layout.list)
        .child(header.key("live-review-list-header"));
    if let Some(prompt) = empty::sign_in_prompt(model) {
        left = left.child(prompt);
    }
    left.child(list.key("live-review-list"))
}

fn remote_header(model: &Model, mr: &MergeRequest, commits_count: Option<usize>) -> El {
    let num = request_number(model.host, mr.iid);
    let author = if mr.author.username.is_empty() {
        mr.author.name.as_str()
    } else {
        mr.author.username.as_str()
    };
    let commits_text = match commits_count {
        Some(1) => "1 commit".to_owned(),
        Some(n) => format!("{n} commits"),
        None => "… commits".to_owned(),
    };
    let meta = strip(8.)
        .child(mono(&num, 13., MUTED))
        .child(label(&format!("by {author}"), 13., MUTED))
        .child(label("·", 13., FAINT))
        .child(mono(&mr.source_branch, 13., SUB))
        .child(
            rune::icon(
                crate::ui::glyphs::Glyph::ChevronRight.or(&BRANCH_ARROW),
                12.,
            )
            .color(c(MUTED)),
        )
        .child(mono(&mr.target_branch, 13., SUB))
        .child(label("·", 13., FAINT))
        .child(label(&commits_text, 13., MUTED));
    let title = col()
        .grow(1.)
        .min_w(0.)
        .gap(6.)
        .child(heading(&mr.title, 16.).font(font(16., 600.)).wrap())
        .child(row().scroll_x().child(meta));

    merge::header(model, title)
}

fn status_banner(model: &Model) -> Option<El> {
    if let Some(error) = &model.error {
        return Some(
            row()
                .px(24.)
                .py(8.)
                .fill(c(DIFF_DEL_BG))
                .child(label(error, 12.5, RED).wrap()),
        );
    }
    if let Some(notice) = &model.notice {
        return Some(
            row()
                .px(24.)
                .py(8.)
                .fill(c(DIFF_ADD_BG))
                .child(label(notice, 12.5, GREEN).wrap()),
        );
    }
    model.busy.as_ref().map(|busy| {
        row()
            .px(24.)
            .py(6.)
            .fill(c(DIFF_HUNK_BG))
            .child(label(busy, 12., MUTED))
    })
}

pub(crate) fn view(model: &Model, group: &Group, width: f32) -> El {
    let layout = Layout::new(model, width);
    let Some((selected_index, mr)) = model.selected_remote() else {
        if !group.reviews.is_empty() {
            return local::view_local(model, group, layout);
        }
        return empty::view(model, group, layout);
    };
    let commits_count = model
        .active_detail()
        .and_then(|detail| match &detail.commits {
            Fetched::Ready(commits) => Some(commits.len()),
            Fetched::Failed(_) => None,
        });
    let changes_count = model
        .active_detail()
        .and_then(|detail| match &detail.changes {
            Fetched::Ready(changes) => Some(changes.len()),
            Fetched::Failed(_) => None,
        });
    let open_threads = model.open_thread_count();
    let face = match model.tab {
        Tab::Overview => overview::view(model, mr),
        Tab::Changes => changes::view(model, layout),
        Tab::Pipeline => details::pipeline(model, mr),
        Tab::Commits => details::commits(model),
    };
    let mut main = panel()
        .grow(1.)
        .min_w(0.)
        .child(remote_header(model, mr, commits_count).key("live-review-header"))
        .child(
            tab_bar(
                model.tab,
                if open_threads > 0 {
                    open_threads.to_string()
                } else {
                    String::new()
                },
                changes_count.map_or_else(String::new, |n| n.to_string()),
                commits_count.map_or_else(String::new, |n| n.to_string()),
            )
            .key("live-review-tab-bar"),
        )
        .child(el().key("live-review-divider").h(1.).fill(hair()));
    if let Some(banner) = status_banner(model) {
        main = main.child(banner.key("live-review-banner"));
    }
    main = main.child(face.key(format!("live-review-face-{:?}", model.tab)));
    layout.panels(
        model,
        || remote_list_panel(model, selected_index, layout),
        main,
    )
}
