use super::super::tests::{project_path, remote_runtime, sample_detail, sample_mr, sample_user};
use super::*;
use crate::test_support::press;
use krad_domain::review::Approval;
use krad_protocol::ReviewAnswer;

#[test]
fn only_an_open_ready_head_can_be_confirmed() {
    let mut mr = sample_mr(412, "Review");
    assert!(merge_head(&mr).is_err());
    for status in [
        MergeStatus::Checking,
        MergeStatus::NotApproved,
        MergeStatus::CiStillRunning,
        MergeStatus::CiMustPass,
        MergeStatus::Conflict,
        MergeStatus::NeedRebase,
        MergeStatus::DiscussionsNotResolved,
    ] {
        mr.detailed_merge_status = Some(status);
        assert!(merge_head(&mr).is_err());
    }
    mr.detailed_merge_status = Some(MergeStatus::Mergeable);
    assert!(merge_head(&mr).is_ok());
    mr.draft = true;
    assert!(merge_head(&mr).is_err());
    mr.draft = false;
    mr.has_conflicts = true;
    assert!(merge_head(&mr).is_err());
    mr.has_conflicts = false;
    mr.state = MergeRequestState::Merged;
    assert!(merge_head(&mr).is_err());
    mr.state = MergeRequestState::Opened;
    mr.sha = None;
    assert!(merge_head(&mr).is_err());
}

#[test]
fn changed_head_cancels_confirmation_and_forks_keep_their_branch() {
    let mut rt = remote_runtime(&project_path());
    press(&mut rt, "live-review-merge");
    let model = &mut rt.state.home.review;
    let Some(old) = model.confirmation.clone() else {
        unreachable!()
    };
    let mut mr = sample_mr(412, "Updated");
    mr.sha = Some(CommitSha("bbbbbbbbbb".into()));
    mr.head_repository = HeadRepository::Fork(None);
    mr.detailed_merge_status = Some(MergeStatus::Mergeable);
    model.apply_answer(ReviewAnswer::Detail {
        detail: sample_detail(mr),
    });
    assert!(model.confirmation.is_none());
    model.submit_merge(&old);
    assert!(model.take_action().is_none());
    rt.update(|_, _| {});
    rt.frame(0.);
    press(&mut rt, "live-review-merge");
    assert!(!rt.a11y_json().contains("Delete source branch"));
    press(&mut rt, "cancel-merge");
    assert!(rt.state.home.review.take_action().is_none());
}

#[test]
fn squash_and_branch_removal_require_explicit_selection() {
    let mut rt = remote_runtime(&project_path());
    press(&mut rt, "live-review-merge");
    for _ in 0..30 {
        rt.frame(crate::test_support::FRAME);
    }
    press(&mut rt, "merge-squash");
    assert!(rt
        .state
        .home
        .review
        .confirmation
        .as_ref()
        .is_some_and(|c| c.squash));
    press(&mut rt, "merge-remove");
    assert!(rt
        .state
        .home
        .review
        .confirmation
        .as_ref()
        .is_some_and(|c| c.squash && c.remove));
    press(&mut rt, "confirm-merge");
    assert!(rt.state.home.review.confirmation.is_none());
    assert!(matches!(
        rt.state.home.review.take_action(),
        Some(Action::Write {
            write: ReviewWrite::Merge {
                options: MergeOptions {
                    sha: Some(_),
                    squash: true,
                    should_remove_source_branch: true
                }
            },
            ..
        })
    ));
    assert!(rt.state.home.review.take_action().is_none());
}

#[test]
fn another_reviewers_approval_cannot_be_revoked() {
    let mut rt = remote_runtime(&project_path());
    let mut mr = sample_mr(412, "Review");
    mr.author = sample_user(3, "alex", "Alex");
    let mut detail = sample_detail(mr);
    let model = &mut rt.state.home.review;
    for id in [2, 1] {
        if let Fetched::Ready(a) = &mut detail.approvals {
            a.approved = id == 2;
            a.approved_by = vec![Approval {
                user: sample_user(id, "reviewer", "Reviewer"),
            }];
        }
        model.apply_answer(ReviewAnswer::Detail {
            detail: detail.clone(),
        });
        let expected = if id == 2 {
            ReviewWrite::Approve
        } else {
            ReviewWrite::Revoke
        };
        assert_eq!(model.approval().map(|(_, write)| write), Some(expected));
    }
    model.disconnect();
    assert!(model.approval().is_none());
}

#[test]
fn host_refusal_keeps_approval_unset_and_ci_blocks_merge() {
    use krad_domain::CodeHost;
    for host in [CodeHost::Github, CodeHost::Gitlab] {
        let mut rt = remote_runtime(&project_path());
        rt.update(|s, _| {
            let model = &mut s.home.review;
            model.host = Some(host);
            model.connection = Some(ReviewConnection::Ready {
                host,
                me: sample_user(1, "jordi", "Jordi"),
            });
            let mut mr = sample_mr(412, "Review");
            mr.author = sample_user(3, "alex", "Alex");
            mr.detailed_merge_status = Some(MergeStatus::CiMustPass);
            model.apply_answer(ReviewAnswer::Detail {
                detail: sample_detail(mr),
            });
        });
        rt.frame(0.);
        assert!(rt.find("live-review-merge").is_none());
        assert!(rt.a11y_json().contains("CI must pass"));
        press(&mut rt, "live-review-approve");
        assert!(rt.find("live-review-approve").is_none());
        assert!(matches!(
            rt.state.home.review.take_action(),
            Some(Action::Write {
                write: ReviewWrite::Approve,
                ..
            })
        ));
        rt.update(|s, _| {
            s.home.review.apply_answer(ReviewAnswer::Written {
                failure: Some("Approval denied".into()),
            });
        });
        rt.frame(0.);
        assert!(rt.a11y_json().contains("Approval denied"));
        assert!(rt.find("live-review-approve").is_some());
        assert_eq!(rt.state.home.review.approved_local, None);
        press(&mut rt, "refresh-review-detail");
        assert!(matches!(
            rt.state.home.review.take_action(),
            Some(Action::LoadDetail(_))
        ));
    }
}
