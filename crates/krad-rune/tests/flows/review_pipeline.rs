use super::super::{
    tests::{project_path, remote_runtime, sample_detail, sample_mr},
    Action,
};
use crate::test_support::press;
use krad_domain::review::{HeadRepository, JobId, MergeRequestIid};
use krad_protocol::{Fetched, FixOutcome, ReviewAnswer};

#[test]
fn pipeline_refuses_unavailable_or_non_failing_jobs() {
    let mut rt = remote_runtime(&project_path());
    press(&mut rt, "Pipeline");
    assert!(rt.find("live-review-fix-job-76").is_none());
    assert!(rt.find("live-review-fix-job-78").is_none());
    assert!(rt.find("live-review-fix-job-77").is_some());
    rt.update(|s, _| {
        let mut mr = sample_mr(412, "Fork");
        mr.head_repository = HeadRepository::Fork(None);
        s.home.review.apply_answer(ReviewAnswer::Detail {
            detail: sample_detail(mr),
        });
    });
    rt.frame(0.);
    assert!(rt.find("live-review-fix-job-77").is_none());
    assert!(rt.a11y_json().contains("belongs to a fork"));
    rt.update(|s, _| {
        let mut detail = sample_detail(sample_mr(412, "Missing"));
        detail.request = Fetched::Failed("Unavailable".into());
        s.home.review.apply_answer(ReviewAnswer::Detail { detail });
    });
    rt.frame(0.);
    assert!(rt.find("live-review-fix-job-77").is_none());
    assert!(rt.state.home.review.take_action().is_none());
}

#[test]
fn only_the_matching_job_releases_the_fix_and_a_refusal_allows_retry() {
    let mut rt = remote_runtime(&project_path());
    press(&mut rt, "Pipeline");
    press(&mut rt, "live-review-fix-job-77");
    assert!(rt.find("live-review-fix-job-77").is_none());
    rt.update(|s, _| {
        let m = &mut s.home.review;
        assert!(matches!(
            m.take_action(),
            Some(Action::FixJob { job: JobId(77), .. })
        ));
        assert!(m.fix_target(JobId(77)).is_none());
        m.apply_answer(ReviewAnswer::Fixed {
            job: JobId(78),
            fix: FixOutcome::NoChat,
        });
        assert!(m.write_pending());
        assert!(m.error.is_none());
        m.apply_refused("Access denied".into());
        assert!(!m.write_pending());
    });
    rt.frame(0.);
    assert!(rt.a11y_json().contains("Access denied"));
    press(&mut rt, "live-review-fix-job-77");
    let m = &mut rt.state.home.review;
    assert!(matches!(
        m.take_action(),
        Some(Action::FixJob { job: JobId(77), .. })
    ));
    m.select_remote(MergeRequestIid(409));
    let loading = m.busy.clone();
    assert!(loading.is_some());
    m.apply_answer(ReviewAnswer::Fixed {
        job: JobId(77),
        fix: FixOutcome::Started {
            branch: "runtime-split".into(),
        },
    });
    assert_eq!(m.busy, loading);
    assert!(!m.write_pending());
    assert!(m.notice.is_none());
    assert!(
        matches!(m.take_action(),Some(Action::LoadDetail(request)) if request.iid==MergeRequestIid(409))
    );
}
