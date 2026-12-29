use super::super::{
    format::{change_delta, parse_diff_lines},
    tests::{project_path, remote_runtime, sample_detail, sample_mr},
    Action, Tab,
};
use crate::{
    test_support::{press, FRAME},
    State,
};
use krad_protocol::{Fetched, ReviewAnswer, ReviewWrite};
use rune::Runtime;

const LONG_WORD: usize = 700;

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..30 {
        rt.frame(FRAME);
    }
}

#[test]
fn patch_metadata_does_not_shift_code_starting_with_increment_or_decrement() {
    let diff="diff --git a/a b/a\nindex abc..def\n--- a/a\n+++ b/a\n@@ -8,2 +8,2 @@\n---count;\n\\ No newline at end of file\n+++count;\n next";
    assert_eq!(change_delta(diff), "+1 −1");
    let rows = parse_diff_lines(diff);
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[1].text, "--count;");
    assert_eq!(rows[2].text, "++count;");
    assert_eq!((rows[3].old_line, rows[3].new_line), (Some(9), Some(9)));
}

#[test]
fn inline_reply_follows_the_thread_across_files_and_overview() {
    let mut rt = remote_runtime(&project_path());
    press(&mut rt, "Changes");
    settle(&mut rt);
    press(&mut rt, "live-review-thread-reply-0");
    rt.update(|s, _| s.home.review.draft.reply.replace_text("Review this line"));
    settle(&mut rt);
    press(&mut rt, "live-review-file-1");
    settle(&mut rt);
    assert!(rt.find("live-review-reply-input-0").is_none());
    press(&mut rt, "Overview");
    settle(&mut rt);
    assert!(rt.find("live-review-reply-input-0").is_some());
    press(&mut rt, "review-jump-disc-1");
    settle(&mut rt);
    assert_eq!(rt.state.home.review.tab, Tab::Changes);
    assert_eq!(rt.state.home.review.selected_file, 0);
    press(&mut rt, "live-review-reply-submit-0");
    assert!(
        matches!(rt.state.home.review.take_action(),Some(Action::Write{write:ReviewWrite::Reply{discussion,body},..}) if discussion.0=="disc-1" && body=="Review this line")
    );
}

#[test]
fn long_words_wrap_and_push_the_buttons_down_in_replies_and_comments() -> Result<(), &'static str> {
    for (field, submit) in [
        ("live-review-reply-input-0", "live-review-reply-submit-0"),
        ("live-review-comment-input", "live-review-comment-submit"),
    ] {
        let mut rt = remote_runtime(&project_path());
        press(&mut rt, "Overview");
        settle(&mut rt);
        press(&mut rt, "live-review-thread-reply-0");
        settle(&mut rt);
        let [_, _, _, empty] = rt.presented(field).ok_or("missing field")?.0;
        rt.update(|s, _| {
            let draft = &mut s.home.review.draft;
            draft.reply.replace_text("a".repeat(LONG_WORD));
            draft.comment.replace_text("a".repeat(LONG_WORD));
        });
        settle(&mut rt);
        let [_, top, _, height] = rt.presented(field).ok_or("missing field")?.0;
        let [_, button, _, _] = rt.presented(submit).ok_or("missing button")?.0;
        assert!(height > empty, "{field}: {height} {empty}");
        assert!(top + height <= button, "{field}: {top} {height} {button}");
    }
    Ok(())
}

#[test]
fn showing_a_resolved_thread_keeps_it_resolved_and_sends_nothing() {
    let mut rt = remote_runtime(&project_path());
    rt.update(|s, _| {
        let mut detail = sample_detail(sample_mr(412, "Review"));
        if let Fetched::Ready(threads) = &mut detail.discussions {
            threads[0].notes[0].resolved = true;
        }
        s.home.review.apply_answer(ReviewAnswer::Detail { detail });
    });
    settle(&mut rt);
    press(&mut rt, "live-review-thread-toggle-0");
    settle(&mut rt);
    assert!(rt.a11y_json().contains("Hide resolved"));
    assert_eq!(rt.state.home.review.open_thread_count(), 0);
    assert!(rt.find("live-review-thread-reply-0").is_none());
    press(&mut rt, "Changes");
    settle(&mut rt);
    assert!(rt.a11y_json().contains("Hide resolved"));
    press(&mut rt, "live-review-thread-toggle-0");
    assert!(rt.state.home.review.take_action().is_none());
}

#[test]
fn deep_link_scrolls_to_inline_thread_and_failed_resolution_restores_it() {
    let mut rt = remote_runtime(&project_path());
    rt.update(|s, _| {
        let mut detail = sample_detail(sample_mr(412, "Review"));
        if let Fetched::Ready(files) = &mut detail.changes {
            files[0].diff = format!("@@ -0,0 +1,110 @@\n{}", "+line\n".repeat(110));
        }
        if let Fetched::Ready(threads) = &mut detail.discussions {
            if let Some(position) = &mut threads[0].notes[0].position {
                position.new_line = Some(97);
            }
        }
        s.home.review.apply_answer(ReviewAnswer::Detail { detail });
    });
    settle(&mut rt);
    press(&mut rt, "review-jump-disc-1");
    settle(&mut rt);
    let y =
        crate::test_support::relative_top(&rt, "live-review-thread-disc-1", "live-review-diff-0");
    assert!((0.0..640.).contains(&y), "{y}");
    press(&mut rt, "live-review-thread-toggle-0");
    assert!(
        matches!(rt.state.home.review.take_action(),Some(Action::Write{write:ReviewWrite::Resolve{discussion},..}) if discussion.0=="disc-1")
    );
    rt.update(|s, _| {
        s.home.review.apply_answer(ReviewAnswer::Written {
            failure: Some("Forbidden".into()),
        });
    });
    settle(&mut rt);
    assert_eq!(rt.state.home.review.open_thread_count(), 1);
    assert!(rt.find("live-review-thread-reply-0").is_some());
}
