use super::{format::host_label, Action, Model, COMMENT_CARD_BG};
use crate::{
    runtime::profile::Group,
    ui::widgets::{
        c, clipped_panel as panel, hair, heading, label, sized_button as button, strip, MUTED, RED,
    },
    State,
};
use krad_domain::{CodeHost, GitlabSignIn};
use krad_protocol::{ReviewConnection, SignInWith};
use rune::{col, El};

pub(super) fn left_header(subtitle: &str) -> El {
    strip(8.)
        .h(52.)
        .pl(16.)
        .pr(12.)
        .child(heading("Merge requests", 14.))
        .child(
            label(subtitle, 13., MUTED)
                .min_w(0.)
                .grow(1.)
                .shrink()
                .truncate(),
        )
}

pub(super) fn sign_in_prompt(model: &Model) -> Option<El> {
    let Some(ReviewConnection::SignedOut { reason }) = &model.connection else {
        return None;
    };
    let prefer_github = model.host == Some(CodeHost::Github);
    let prefer_gitlab = model.host == Some(CodeHost::Gitlab);
    let github = button("GitHub", 30., 12., prefer_github)
        .key("live-review-signin-github")
        .focusable(true)
        .on_press(|s: &mut State| {
            s.home
                .review
                .queue(Action::SignIn(SignInWith::GithubDevice));
        });
    let gitlab = button("GitLab", 30., 12., prefer_gitlab)
        .key("live-review-signin-gitlab")
        .focusable(true)
        .on_press(|s: &mut State| {
            s.home.review.queue(Action::SignIn(SignInWith::Gitlab {
                method: GitlabSignIn::Browser,
            }));
        });
    let prompt = col()
        .key("live-review-signin-prompt")
        .mx(8.)
        .mb(8.)
        .padding(12.)
        .gap(8.)
        .radius(8.)
        .fill(c(COMMENT_CARD_BG))
        .border(1., hair())
        .child(heading("Sign in to code host", 13.))
        .child(label(reason, 12., MUTED).wrap())
        .child(strip(8.).child(github).child(gitlab));
    Some(prompt)
}

fn connect_action_bar(model: &Model) -> El {
    let connect = button("Connect code host", 32., 14., true)
        .key("live-review-connect")
        .focusable(true)
        .on_press(|s: &mut State| s.home.review.queue(Action::Connect));
    let refresh = button("Refresh", 32., 12., false)
        .key("live-review-refresh")
        .focusable(true)
        .on_press(|s: &mut State| s.home.review.queue(Action::RefreshList));
    let mut actions = strip(8.).child(connect);
    if matches!(model.connection, Some(ReviewConnection::Ready { .. })) {
        actions = actions.child(refresh);
    }
    actions
}

pub(super) fn view(model: &Model, group: &Group, layout: super::Layout) -> El {
    let subtitle = match &model.project {
        Some(project) => format!("{} · {project}", host_label(model.host)),
        None => format!("Local reviews · {}", group.name),
    };
    let mut left = panel().w(layout.list).child(left_header(&subtitle));
    if model.offline {
        left = left.child(label("No saved reviews", 13., MUTED).px(16.));
    } else if let Some(prompt) = sign_in_prompt(model) {
        left = left.child(prompt);
    } else {
        left = left.child(label("No open merge requests", 13., MUTED).px(16.));
    }
    let mut right = panel()
        .grow(1.)
        .min_w(0.)
        .center()
        .gap(10.)
        .child(heading("Review", 16.));
    if model.offline {
        right = right.child(label("Runtime unavailable · Read only", 13., MUTED));
    } else if let Some(busy) = &model.busy {
        right = right.child(label(busy, 13., MUTED));
    } else if let Some(error) = &model.error {
        right = right.child(label(error, 13., RED).wrap());
    } else if matches!(model.connection, Some(ReviewConnection::Ready { .. })) {
        right = right.child(label(
            "No open merge requests for this project.",
            13.,
            MUTED,
        ));
    } else {
        right = right.child(label(
            "Connect GitLab or GitHub to review merge requests, diffs, and CI pipelines.",
            13.,
            MUTED,
        ));
    }
    if !model.offline {
        right = right.child(connect_action_bar(model));
    }
    layout.panels(model, || left, right)
}
