use super::{Action, Model};
use crate::{
    ui::widgets::{button, label, space, strip, switch, MUTED, SUB},
    State,
};
use krad_domain::review::{
    Approvals, CommitSha, HeadRepository, MergeOptions, MergeRequest, MergeRequestState,
    MergeStatus,
};
use krad_protocol::{Fetched, RequestRef, ReviewConnection, ReviewWrite};
use rune::{col, El};

#[derive(PartialEq, Eq, Clone)]
pub(super) struct Confirmation {
    request: RequestRef,
    sha: CommitSha,
    squash: bool,
    remove: bool,
}

fn merge_head(mr: &MergeRequest) -> Result<&CommitSha, &'static str> {
    if mr.state != MergeRequestState::Opened {
        return Err("Request is not open");
    }
    if mr.draft {
        return Err("Draft");
    }
    if mr.has_conflicts {
        return Err("Resolve conflicts");
    }
    match mr.detailed_merge_status {
        Some(MergeStatus::Mergeable) => mr
            .sha
            .as_ref()
            .filter(|s| !s.0.is_empty())
            .ok_or("Missing commit"),
        Some(MergeStatus::DraftStatus) => Err("Draft"),
        Some(MergeStatus::Conflict) => Err("Resolve conflicts"),
        Some(MergeStatus::NeedRebase) => Err("Rebase required"),
        Some(MergeStatus::NotApproved) => Err("Approval required"),
        Some(MergeStatus::DiscussionsNotResolved) => Err("Resolve discussions"),
        Some(MergeStatus::CiMustPass) => Err("CI must pass"),
        Some(MergeStatus::CiStillRunning) => Err("CI running"),
        Some(MergeStatus::Checking) => Err("Checking merge…"),
        _ => Err("Merge status unknown"),
    }
}

impl Model {
    pub(super) fn my_approval(&self, approvals: &Approvals) -> bool {
        matches!(&self.connection, Some(ReviewConnection::Ready{me,..}) if approvals.approved_by.iter().any(|a| a.user.id == me.id))
    }

    fn current_request(&self) -> Option<&MergeRequest> {
        if !self.writable()
            || self.busy.is_some()
            || self.write_pending()
            || !self.pending.is_empty()
        {
            return None;
        }
        let detail = self.active_detail()?;
        match &detail.request {
            Fetched::Ready(mr) if mr.iid == detail.iid => Some(mr),
            _ => None,
        }
    }

    fn approval(&self) -> Option<(RequestRef, ReviewWrite)> {
        let mr = self.current_request()?;
        if mr.state != MergeRequestState::Opened {
            return None;
        }
        let Fetched::Ready(approvals) = &self.active_detail()?.approvals else {
            return None;
        };
        let mine = self
            .approved_local
            .unwrap_or_else(|| self.my_approval(approvals));
        if !mine
            && matches!(&self.connection,Some(ReviewConnection::Ready{me,..}) if me.id == mr.author.id)
        {
            return None;
        }
        Some((
            self.request_ref_for(mr.iid)?,
            if mine {
                ReviewWrite::Revoke
            } else {
                ReviewWrite::Approve
            },
        ))
    }

    fn submit_merge(&mut self, expected: &Confirmation) {
        if self.confirmation.take().as_ref() != Some(expected) {
            return;
        }
        let Some(mr) = self.current_request() else {
            return;
        };
        if !self.is_current(&expected.request)
            || merge_head(mr) != Ok(&expected.sha)
            || (expected.remove && mr.head_repository != HeadRepository::Same)
        {
            return;
        }
        self.queue(Action::Write {
            request: expected.request.clone(),
            write: ReviewWrite::Merge {
                options: MergeOptions {
                    sha: Some(expected.sha.clone()),
                    squash: expected.squash,
                    should_remove_source_branch: expected.remove,
                },
            },
        });
    }
}

fn action(
    key: &'static str,
    text: &'static str,
    primary: bool,
    f: impl Fn(&mut Model) + 'static,
) -> El {
    button(text, primary)
        .key(key)
        .label(text)
        .role("button")
        .focusable(true)
        .on_press(move |s: &mut State| f(&mut s.home.review))
}

pub(super) fn header(model: &Model, title: El) -> El {
    let mut bar = strip(10.)
        .key("review-request-title")
        .pt(18.)
        .px(24.)
        .child(title);
    let Some(mr) = model.current_request() else {
        if model.busy.is_none()
            && model.writable()
            && model.pending.is_empty()
            && !model.write_pending()
        {
            bar = bar.child(refresh());
        }
        return col().child(bar);
    };
    if let Some(confirm) = &model.confirmation {
        return col().gap(10.).child(bar).child(confirm_bar(confirm, mr));
    }
    if let Some(approval) = model.approval() {
        let text = if approval.1 == ReviewWrite::Revoke {
            "Revoke approval"
        } else {
            "Approve"
        };
        bar = bar.child(action("live-review-approve", text, false, move |m| {
            if let Some((request, write)) = m.approval().filter(|a| a == &approval) {
                m.queue(Action::Write { request, write });
            }
        }));
    }
    col().child(match merge_head(mr) {
        Ok(sha) => {
            let sha = sha.clone();
            let target = model.request_ref_for(mr.iid);
            bar.child(action("live-review-merge", "Merge…", true, move |m| {
                if let Some(request) = target.as_ref().filter(|r| m.is_current(r)) {
                    if m.current_request().and_then(|mr| merge_head(mr).ok()) == Some(&sha) {
                        m.confirmation = Some(Confirmation {
                            request: request.clone(),
                            sha: sha.clone(),
                            squash: false,
                            remove: false,
                        });
                    }
                }
            }))
        }
        Err(reason) => bar.child(label(reason, 12., MUTED)).child(refresh()),
    })
}

fn refresh() -> El {
    action("refresh-review-detail", "Refresh", false, |m| {
        if let Some(request) = m.selected_iid.and_then(|iid| m.request_ref_for(iid)) {
            m.queue(Action::LoadDetail(request));
        }
    })
}

fn option(
    key: &'static str,
    text: &'static str,
    value: bool,
    field: fn(&mut Confirmation) -> &mut bool,
) -> El {
    strip(6.)
        .key(key)
        .fill(crate::ui::theme::wash().alpha(0.04))
        .radius(6.)
        .px(8.)
        .label(text)
        .role("button")
        .focusable(true)
        .h(32.)
        .child(switch(value, true))
        .child(label(text, 13., SUB))
        .on_press(move |s: &mut State| {
            if let Some(confirm) = &mut s.home.review.confirmation {
                *field(confirm) = !value;
            }
        })
}

fn confirm_bar(confirm: &Confirmation, mr: &MergeRequest) -> El {
    let mut options = strip(14.).px(24.).child(option(
        "merge-squash",
        "Squash commits",
        confirm.squash,
        |c| &mut c.squash,
    ));
    if mr.head_repository == HeadRepository::Same {
        options = options.child(option(
            "merge-remove",
            "Delete source branch",
            confirm.remove,
            |c| &mut c.remove,
        ));
    }
    let summary = format!(
        "Merge {} at {} into {}?",
        mr.source_branch,
        confirm.sha.short(),
        mr.target_branch
    );
    let expected = confirm.clone();
    col().gap(6.).child(options).child(
        strip(10.)
            .px(24.)
            .child(label(&summary, 13., SUB).wrap())
            .child(space())
            .child(action("cancel-merge", "Cancel", false, |m| {
                m.confirmation = None;
            }))
            .child(action("confirm-merge", "Confirm merge", true, move |m| {
                m.submit_merge(&expected);
            })),
    )
}

#[cfg(test)]
#[path = "../../../tests/flows/review_merge.rs"]
mod tests;
