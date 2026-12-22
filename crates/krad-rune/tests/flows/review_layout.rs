use super::super::tests::{project_path, remote_at};
use crate::{
    test_support::{press, FRAME},
    State,
};
use rune::Runtime;

fn bounds(rt: &Runtime<State>, key: &str) -> [f32; 4] {
    rt.presented(key).map_or([f32::NAN; 4], |(rect, _)| rect)
}
fn settle(rt: &mut Runtime<State>) {
    for _ in 0..24 {
        rt.frame(FRAME);
    }
}

#[test]
fn narrow_review_keeps_the_file_when_switching_between_list_and_detail() {
    let mut rt = remote_at(&project_path(), 560.);
    assert!(rt.find("Resize review list").is_none());
    press(&mut rt, "Changes");
    settle(&mut rt);
    press(&mut rt, "live-review-file-1");
    assert_eq!(rt.state.home.review.selected_file, 1);
    let [x, _, w, _] = bounds(&rt, "live-review-diff-1");
    assert!(x >= 0. && w > 540. && x + w <= 560.1, "{x} {w}");
    press(&mut rt, "review-switch-pane");
    settle(&mut rt);
    press(&mut rt, "live-review-mr-412");
    settle(&mut rt);
    assert!(rt.find("live-review-diff-1").is_some());
    press(&mut rt, "review-switch-pane");
    settle(&mut rt);
    press(&mut rt, "live-review-mr-409");
    assert_eq!(rt.state.home.review.selected_file, 0);
    assert!(!rt.state.home.review.show_requests);
}

#[test]
fn dragging_the_file_divider_preserves_selection_and_leaves_room_for_code() {
    let mut rt = remote_at(&project_path(), 1200.);
    press(&mut rt, "Changes");
    settle(&mut rt);
    press(&mut rt, "live-review-file-1");
    settle(&mut rt);
    let [_, _, before, _] = bounds(&rt, "review-files");
    let (x, y) = rt.find("Resize review files").unwrap_or_default();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_move(x + 210., y);
    rt.pointer_up(x + 210., y);
    settle(&mut rt);
    let [_, _, after, _] = bounds(&rt, "review-files");
    assert!(after > before + 100., "{before} {after}");
    let [left, _, width, _] = bounds(&rt, "live-review-diff-1");
    assert!(width >= 507. && left + width <= 1200.1, "{left} {width}");
    assert_eq!(rt.state.home.review.selected_file, 1);
}

#[test]
fn intermediate_width_preserves_both_request_and_file_navigation() {
    let mut rt = remote_at(&project_path(), 900.);
    press(&mut rt, "Changes");
    settle(&mut rt);
    assert!(rt.find("live-review-mr-409").is_some());
    assert!(rt.find("Resize review files").is_none());
    let [left, top, width, _] = bounds(&rt, "live-review-diff-0");
    let [_, files_top, _, height] = bounds(&rt, "review-files");
    assert!(
        width >= 599. && left + width <= 900.1 && top >= files_top + height,
        "{left} {width} {top}"
    );
    press(&mut rt, "live-review-file-1");
    assert_eq!(rt.state.home.review.selected_file, 1);
}

#[test]
fn wrapped_lines_move_the_thread_below_the_full_change() {
    use super::super::tests::{sample_detail, sample_mr};
    use krad_protocol::{Fetched, ReviewAnswer};
    let mut rt = remote_at(&project_path(), 560.);
    press(&mut rt, "Changes");
    settle(&mut rt);
    let offset = |rt: &Runtime<State>| {
        crate::test_support::relative_top(rt, "live-review-thread-disc-1", "live-review-diff-0")
    };
    let before = offset(&rt);
    rt.update(|s, _| {
        let mut detail = sample_detail(sample_mr(412, "Review"));
        if let Fetched::Ready(files) = &mut detail.changes {
            files[0].diff = files[0]
                .diff
                .replace("follow();", &"process(value); ".repeat(20));
        }
        s.home.review.apply_answer(ReviewAnswer::Detail { detail });
    });
    settle(&mut rt);
    let after = offset(&rt);
    assert!(after > before + 40., "{before} {after}");
    let [x, _, width, _] = bounds(&rt, "live-review-thread-toggle-0");
    assert!(x > 0. && x + width <= 560.1);
}
