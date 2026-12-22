use super::*;
use crate::test_support::press;
use krad_domain::parse_patch;
use rune::{Env, Runtime};
use std::{fmt::Write, path::PathBuf};

const PATCH: &str = concat!(
    "diff --git a/src/lib.rs b/src/lib.rs\n",
    "index 1111111111111111111111111111111111111111..2222222222222222222222222222222222222222 100644\n",
    "--- a/src/lib.rs\n",
    "+++ b/src/lib.rs\n",
    "@@ -8,3 +8,4 @@\n",
    " pub fn run() {\n",
    "-    first();\n",
    "+    second();\n",
    "+    third();\n",
    " }\n",
);

#[test]
fn old_and_new_positions_advance_independently() {
    let files = parse_patch(PATCH);
    let numbers: Vec<_> = numbered(&files[0].hunks()[0])
        .map(|(number, _, _)| number)
        .collect();
    assert_eq!(numbers, [8, 9, 9, 10, 11]);
    let mut model = Model::default();
    model.set_patches(Ok(files));
    assert_eq!(model.count(), Some(1));
    assert_eq!(
        model.total,
        LineCount {
            added: 2,
            removed: 1
        }
    );
    model.set_patches(Err("Unavailable".into()));
    assert_eq!(model.count(), None);
    assert_eq!(model.total, LineCount::default());
}

#[test]
fn selected_file_folds_and_reopens_and_refresh_drops_missing_paths() {
    let mut state = State::default();
    let patches = parse_patch(&format!("{PATCH}{}", PATCH.replace("lib.rs", "main.rs")));
    state.home.detail.changes.set_patches(Ok(patches));
    let mut rt = Runtime::new(
        state,
        |s: &State, _| view(&s.home.detail.changes, None, &[], 600.),
        (600., 480.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    press(&mut rt, "session-diff-file-1");
    assert_eq!(
        rt.state.home.detail.changes.selected_path(),
        Some(Path::new("src/main.rs"))
    );
    assert!(matches!(
        rt.state.home.detail.changes.detail,
        Detail::Loading
    ));
    press(&mut rt, FOLD);
    assert!(rt.state.home.detail.changes.folded);
    press(&mut rt, FOLD);
    assert!(!rt.state.home.detail.changes.folded);
    rt.state
        .home
        .detail
        .changes
        .set_patches(Ok(parse_patch(PATCH)));
    assert_eq!(rt.state.home.detail.changes.selected, None);
}

#[test]
fn diff_line_uses_only_two_text_nodes_and_reserves_the_gutter() -> Result<(), &'static str> {
    let mut rt = Runtime::new(
        State::default(),
        |_: &State, _| {
            col().child(
                line(
                    GUTTER_WIDTH,
                    42,
                    HunkLineKind::Added,
                    "second();",
                    Language::Rust,
                    None,
                )
                .key("diff-test-line"),
            )
        },
        (300., 200.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.frame(0.);
    let elements = rt.elements();
    let row = elements
        .iter()
        .find(|e| e.key.as_deref() == Some("diff-test-line"))
        .ok_or("missing line")?;
    let prefix = format!("{}/", row.path);
    let children: Vec<_> = elements
        .iter()
        .filter(|e| e.path.starts_with(&prefix))
        .collect();
    assert_eq!(children.len(), 2);
    let text_x = |value: &str| {
        children
            .iter()
            .find(|e| e.text.as_deref() == Some(value))
            .map(|e| e.rect[0])
    };
    assert_eq!(text_x("42"), Some(row.rect[0]));
    assert_eq!(text_x("second();"), Some(row.rect[0] + GUTTER_WIDTH));
    Ok(())
}

#[test]
fn gutter_matches_the_design_and_widens_for_long_files() {
    let files = parse_patch(PATCH);
    assert!((gutter_width(files[0].hunks()) - GUTTER_WIDTH).abs() < f32::EPSILON);
    let long = parse_patch(&PATCH.replace("@@ -8,3 +8,4 @@", "@@ -12000,3 +12000,4 @@"));
    let wide = gutter_width(long[0].hunks());
    assert!((wide - (EDGE_WIDTH + 5. * DIGIT_WIDTH + GUTTER_PAD)).abs() < f32::EPSILON);
}

#[test]
fn word_diff_detects_common_prefix_suffix_and_utf8_boundaries() {
    let removed = "        self.tx.try_send(e).ok();";
    let added = "        self.tx.send(e).await?;";
    let (rem_range, add_range) = changed_ranges(removed, added);
    assert_eq!(rem_range.map(|r| &removed[r]), Some("try_send(e).ok()"));
    assert_eq!(add_range.map(|r| &added[r]), Some("send(e).await?"));

    let (utf_rem, utf_add) = changed_ranges("café!", "cafè!");
    assert_eq!(utf_rem.map(|r| &"café!"[r]), Some("é"));
    assert_eq!(utf_add.map(|r| &"cafè!"[r]), Some("è"));

    let mut files = parse_patch(PATCH);
    let prepared = Prepared::from(files.remove(0));
    let marks: Vec<_> = prepared
        .rows
        .iter()
        .filter_map(|row| match *row {
            DiffRow::Line {
                hunk, line, pair, ..
            } => Some(prepared.mark(hunk, line, pair)),
            DiffRow::Gap(_) => None,
        })
        .collect();
    assert_eq!(marks, [None, Some(4..9), Some(4..10), None, None]);
}

#[test]
fn loading_and_refreshing_patches_preserves_panel_identity() {
    let mut rt = Runtime::new(
        State::default(),
        |s: &State, _| view(&s.home.detail.changes, None, &[], 600.).key("changes-content"),
        (600., 480.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.enable_key_warnings();
    rt.frame(0.);
    for result in [
        Ok(parse_patch(PATCH)),
        Err("Unavailable".into()),
        Ok(parse_patch(PATCH)),
        Ok(Vec::new()),
    ] {
        let populated = result.as_ref().is_ok_and(|files| !files.is_empty());
        rt.update(|s, _| s.home.detail.changes.set_patches(result));
        rt.frame(0.);
        assert_eq!(rt.key_warnings(), Some([].as_slice()));
        assert_eq!(rt.find("session-diff-file-0").is_some(), populated);
    }
}

const FILE_COUNT: usize = 7077;
const LONG_DIFF_LINES: usize = 20_000;

fn metadata(count: usize) -> Vec<FilePatch> {
    let patch: String = (0..count)
        .map(|index| {
            PATCH.replace(
                "src/lib.rs",
                &format!("crate{}/src/file{index}.rs", index % 40),
            )
        })
        .collect();
    parse_patch(&patch)
        .into_iter()
        .map(|file| FilePatch {
            body: PatchBody::Text(Vec::new()),
            ..file
        })
        .collect()
}

fn long_diff(path: &str) -> FilePatch {
    let lines = (0..LONG_DIFF_LINES / 2).fold(String::new(), |mut lines, index| {
        let _ = writeln!(lines, "-old {index}\n+new {index}");
        lines
    });
    parse_patch(&format!(
        "diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -1,{LONG_DIFF_LINES} +1,{LONG_DIFF_LINES} @@\n{lines}"
    ))
    .remove(0)
}

fn scene(files: Vec<FilePatch>) -> Runtime<State> {
    let mut state = State::default();
    state.home.detail.changes.set_patches(Ok(files));
    let mut rt = Runtime::new(
        state,
        |s: &State, _| view(&s.home.detail.changes, None, &[], 600.),
        (900., 600.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.add_static_font(include_bytes!(
        "../../../../../assets/fonts/Inter-Regular.ttf"
    ));
    rt.add_static_font(include_bytes!(
        "../../../../../assets/fonts/IBMPlexMono-Regular.ttf"
    ));
    rt.set_font_families(crate::app::FONT_FAMILIES.0, crate::app::FONT_FAMILIES.1);
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

fn check_visible_rows(rt: &Runtime<State>, prefix: &str, height: f32) {
    let count = rt
        .elements()
        .iter()
        .filter_map(|element| element.key.as_deref())
        .filter_map(|key| key.strip_prefix(prefix))
        .filter(|suffix| suffix.parse::<usize>().is_ok())
        .count();
    let viewport = 600.;
    let allowance = 2. * viewport + height;
    assert!(
        count > 0 && f32::from(u16::try_from(count).unwrap_or(u16::MAX)) * height <= allowance,
        "{count} rows for {prefix}"
    );
}

#[test]
fn thousands_of_files_build_only_the_visible_rows() {
    let files = metadata(FILE_COUNT);
    let last = files[FILE_COUNT - 1].path.clone();
    let rt = scene(files);
    let model = &rt.state.home.detail.changes;
    assert_eq!(model.count(), Some(FILE_COUNT));
    assert!(rt.find("diff-folder-icon-crate0/src").is_some());
    assert!(rt.find("diff-file-icon-0").is_some());
    assert!(rt
        .find(&format!("diff-file-icon-{}", FILE_COUNT - 1))
        .is_none());
    assert_eq!(model.rows.len(), FILE_COUNT + 40);
    check_visible_rows(&rt, "session-diff-file-", LIST_ROW_HEIGHT);
    assert!(rt.find("session-diff-file-0").is_some());
    assert!(rt.find("session-diff-folder-crate0/src").is_some());
    assert!(rt.find(&files::entry_key(FILE_COUNT - 1)).is_none());
    assert_ne!(model.selected_path(), Some(last.as_path()));
    assert_eq!(
        model.selected_path(),
        Some(Path::new("crate0/src/file0.rs"))
    );
    assert!(rt.find("session-diff-detail-status").is_some());
}

#[test]
fn only_the_selected_detail_is_kept_and_stale_details_are_ignored() {
    let mut rt = scene(metadata(FILE_COUNT));
    let first = PathBuf::from("crate0/src/file0.rs");
    rt.update(|s, _| {
        s.home
            .detail
            .changes
            .set_detail(&first, Ok(long_diff("crate0/src/file0.rs")));
    });
    rt.frame(0.);
    let rows = match &rt.state.home.detail.changes.detail {
        Detail::Ready(prepared) => prepared.rows.len(),
        Detail::Loading | Detail::Failed(..) => 0,
    };
    assert_eq!(rows, LONG_DIFF_LINES);
    check_visible_rows(&rt, "session-diff-line-", ROW_HEIGHT);
    assert_eq!(rt.state.home.detail.changes.rows.len(), FILE_COUNT + 40);
    assert!(rt.find("session-diff-line-0").is_some());
    assert!(rt
        .find(&format!("session-diff-line-{}", LONG_DIFF_LINES - 1))
        .is_none());

    press(&mut rt, "session-diff-file-40");
    let second = PathBuf::from("crate0/src/file40.rs");
    assert_eq!(
        rt.state.home.detail.changes.selected_path(),
        Some(second.as_path())
    );
    assert!(matches!(
        rt.state.home.detail.changes.detail,
        Detail::Loading
    ));
    assert!(rt.find("session-diff-line-0").is_none());

    rt.update(|s, _| {
        s.home
            .detail
            .changes
            .set_detail(&first, Ok(long_diff("crate0/src/file0.rs")));
    });
    assert!(matches!(
        rt.state.home.detail.changes.detail,
        Detail::Loading
    ));

    rt.update(|s, _| {
        s.home
            .detail
            .changes
            .set_detail(&second, Err("Diff unavailable".into()));
    });
    rt.frame(0.);
    assert!(matches!(
        rt.state.home.detail.changes.detail,
        Detail::Failed(..)
    ));
    assert!(rt.find("session-diff-detail-status").is_some());

    rt.update(|s, _| s.home.detail.changes.loading_detail());
    assert!(matches!(
        rt.state.home.detail.changes.detail,
        Detail::Loading
    ));
}

#[test]
fn refreshing_the_list_keeps_a_matching_detail_and_drops_a_vanished_one() {
    let mut model = Model::default();
    model.set_patches(Ok(metadata(3)));
    let first = PathBuf::from("crate0/src/file0.rs");
    model.set_detail(&first, Ok(long_diff("crate0/src/file0.rs")));
    model.set_patches(Ok(metadata(3)));
    assert!(matches!(model.detail, Detail::Ready(_)));
    model.set_patches(Ok(metadata(3).split_off(1)));
    assert_eq!(
        model.selected_path(),
        Some(Path::new("crate1/src/file1.rs"))
    );
    assert!(matches!(model.detail, Detail::Loading));
}

#[test]
fn returning_to_a_file_before_polling_requests_its_detail_again() {
    let files = metadata(2);
    let first = files[0].path.clone();
    let second = files[1].path.clone();
    let mut model = Model::from_paths(files, None);
    assert_eq!(model.requested_path(), Some(first.as_path()));
    model.set_detail(&first, Err("unavailable".into()));
    assert_eq!(model.requested_path(), None);
    model.select(1, second);
    model.select(0, first.clone());
    model.folded = true;
    assert_eq!(model.requested_path(), None);
    model.folded = false;
    assert_eq!(model.requested_path(), Some(first.as_path()));
}

thread_local! {
    static ENTRIES: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
    static HIGHLIGHTS: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
    static KEY_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(super) fn count_entry(index: usize) {
    ENTRIES.with_borrow_mut(|entries| entries.push(index));
}

#[test]
fn scrolling_code_reuses_file_entries_and_refresh_updates_their_actions() -> Result<(), &'static str>
{
    let mut rt = scene(metadata(4));
    let path = "crate0/src/file0.rs";
    rt.update(|s, _| {
        s.home
            .detail
            .changes
            .set_detail(Path::new(path), Ok(long_diff(path)));
    });
    rt.frame(0.);
    rt.settle_all();
    let (x, y) = rt.find("session-diff-line-4").ok_or("missing line")?;
    assert!(ENTRIES.with_borrow(|entries| entries.contains(&1)));
    ENTRIES.with_borrow_mut(Vec::clear);
    for _ in 0..10 {
        rt.wheel(x, y, -120.);
        rt.frame(1. / 60.);
    }
    rt.settle_all();
    assert!(rt.find("session-diff-line-0").is_none());
    assert_eq!(ENTRIES.with_borrow(Vec::len), 0);
    press(&mut rt, &files::entry_key(1));
    rt.settle_all();
    assert_eq!(ENTRIES.with_borrow_mut(std::mem::take), [0, 1]);
    let mut files = metadata(4);
    files[2].status = PatchStatus::Deleted;
    files[3].path = PathBuf::from("crate3/src/changed.rs");
    rt.update(|s, _| s.home.detail.changes.set_patches(Ok(files)));
    rt.frame(0.);
    rt.settle_all();
    assert_eq!(ENTRIES.with_borrow_mut(std::mem::take), [2, 3]);
    rt.set_system_dark(false);
    rt.frame(0.);
    rt.settle_all();
    assert_eq!(ENTRIES.with_borrow_mut(std::mem::take), [0, 1, 2, 3]);
    press(&mut rt, &files::entry_key(3));
    assert_eq!(
        rt.state.home.detail.changes.selected_path(),
        Some(Path::new("crate3/src/changed.rs"))
    );
    Ok(())
}

pub(super) fn count_highlight(at: usize) {
    HIGHLIGHTS.with_borrow_mut(|rows| rows.push(at));
}

#[test]
fn unchanged_diff_rows_skip_highlighting_but_refresh_repaints_edited_text() {
    let mut rt = scene(parse_patch(PATCH));
    let install = |rt: &mut Runtime<State>, patch: &str| {
        let file = parse_patch(patch).remove(0);
        rt.update(|s, _| {
            s.home
                .detail
                .changes
                .set_detail(Path::new("src/lib.rs"), Ok(file));
        });
        rt.frame(0.);
        rt.settle_all();
    };
    HIGHLIGHTS.with_borrow_mut(Vec::clear);
    install(&mut rt, PATCH);
    assert!(HIGHLIGHTS.with_borrow(Vec::len) > 0);
    HIGHLIGHTS.with_borrow_mut(Vec::clear);
    rt.update(|s, _| s.home.detail.changes.total.added += 1);
    rt.frame(0.);
    assert_eq!(HIGHLIGHTS.with_borrow(Vec::len), 0);
    install(&mut rt, &PATCH.replace("second();", "edited();"));
    assert!(HIGHLIGHTS.with_borrow(Vec::len) > 0);
}

pub(super) fn count_key() {
    KEY_CALLS.set(KEY_CALLS.get() + 1);
}

#[test]
fn rebuilding_a_long_diff_skips_offscreen_keys() {
    let mut rt = scene(metadata(FILE_COUNT));
    let path = "crate0/src/file0.rs";
    rt.update(|s, _| {
        s.home
            .detail
            .changes
            .set_detail(Path::new(path), Ok(long_diff(path)));
    });
    rt.frame(0.);
    rt.settle_all();
    KEY_CALLS.set(0);
    rt.update(|s, _| s.home.detail.changes.total.added = 1);
    rt.frame(0.);
    let calls = KEY_CALLS.get();
    assert!(calls < 200, "rebuilt {calls} row keys");
}

#[test]
fn replacing_a_folder_with_the_same_number_of_rows_updates_the_keys() {
    let mut files = metadata(3);
    files[1].path = PathBuf::from("src/second.rs");
    files[0].path = PathBuf::from("src/first.rs");
    let mut rt = scene(files.clone());
    assert!(rt.find("session-diff-folder-crate2/src").is_some());
    let version = rt.state.home.detail.changes.row_version;
    files[2].path = PathBuf::from("crate3/src/file2.rs");
    rt.update(|s, _| s.home.detail.changes.set_patches(Ok(files)));
    rt.frame(0.);
    assert_ne!(rt.state.home.detail.changes.row_version, version);
    assert!(rt.find("session-diff-folder-crate3/src").is_some());
    assert!(rt.find("session-diff-folder-crate2/src").is_none());
}

#[test]
fn folders_fold_and_the_list_changes_view_and_order() {
    let mut rt = scene(metadata(3));
    let shown = |rt: &Runtime<State>, index| rt.find(&files::entry_key(index)).is_some();
    press(&mut rt, "session-diff-folder-crate1/src");
    rt.settle_all();
    rt.frame(0.);
    assert!(shown(&rt, 0) && !shown(&rt, 1) && shown(&rt, 2));
    rt.update(|s, _| s.home.detail.changes.set_patches(Ok(metadata(3))));
    rt.frame(0.);
    assert!(!shown(&rt, 1), "a refresh keeps the folder folded");
    press(&mut rt, toolbar::FOLD_ALL);
    rt.settle_all();
    rt.frame(0.);
    assert!(!shown(&rt, 0) && !shown(&rt, 2));
    press(&mut rt, toolbar::UNFOLD_ALL);
    rt.settle_all();
    rt.frame(0.);
    assert!(shown(&rt, 0) && shown(&rt, 1) && shown(&rt, 2));

    press(&mut rt, toolbar::AS_LIST);
    rt.settle_all();
    rt.frame(0.);
    assert!(rt.find("session-diff-folder-crate0/src").is_none());
    press(&mut rt, toolbar::SORT);
    press(&mut rt, toolbar::title(krad_store::FileSort::NameReversed));
    rt.settle_all();
    rt.frame(0.);
    assert!(rt.find("sort-files-menu").is_none());
    let top = |rt: &Runtime<State>, index| rt.find(&files::entry_key(index)).map(|(_, y)| y);
    assert!(top(&rt, 2) < top(&rt, 0));
    assert!(rt.find(toolbar::AS_TREE).is_some());
}

#[test]
fn narrow_panel_reclaims_the_list_width_and_returns_focus_after_selection(
) -> Result<(), &'static str> {
    use crate::test_support::{focused, key};
    let mut state = State::default();
    let patches = parse_patch(&format!("{PATCH}{}", PATCH.replace("lib.rs", "main.rs")));
    state.home.detail.changes = Model::from_paths(patches, None);
    let mut rt = Runtime::new(
        state,
        |s: &State, _| view(&s.home.detail.changes, None, &[], 320.),
        (320., 480.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    let (bounds, _) = rt.presented("session-diff-code").ok_or("missing code")?;
    assert!((bounds[2] - 320.).abs() < 0.1);
    assert!(rt.find("session-diff-files").is_none());
    rt.update(|_, tx| tx.focus(files::BROWSE, true));
    rt.frame(0.);
    key(&mut rt, rune::Key::Enter);
    rt.settle_all();
    rt.frame(0.);
    assert!(rt.find(&files::entry_key(1)).is_some());
    assert_eq!(
        rt.state.home.detail.changes.requested_path(),
        Some(Path::new("src/lib.rs"))
    );
    press(&mut rt, &files::entry_key(1));
    assert_eq!(
        rt.state.home.detail.changes.requested_path(),
        Some(Path::new("src/main.rs"))
    );
    assert_eq!(focused(&rt).as_deref(), Some(files::BROWSE));
    assert!(rt.find("session-diff-files").is_none());
    Ok(())
}

#[test]
fn compact_list_only_builds_visible_entries_when_expanded() {
    let mut state = State::default();
    state.home.detail.changes = Model::from_paths(metadata(FILE_COUNT), None);
    let mut rt = Runtime::new(
        state,
        |s: &State, _| view(&s.home.detail.changes, None, &[], 420.),
        (420., 480.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.frame(0.);
    assert!(rt.find(&files::entry_key(0)).is_none());
    press(&mut rt, files::BROWSE);
    assert!(rt.find(&files::entry_key(0)).is_some());
    assert!(rt.find(&files::entry_key(FILE_COUNT - 1)).is_none());
    press(&mut rt, files::BROWSE);
    assert!(rt.find(&files::entry_key(0)).is_none());
}

#[test]
fn large_diff_highlights_only_new_rows_during_scrolling() -> Result<(), &'static str> {
    let mut rt = scene(metadata(1));
    let path = "crate0/src/file0.rs";
    rt.update(|s, _| {
        s.home
            .detail
            .changes
            .set_detail(Path::new(path), Ok(long_diff(path)));
    });
    rt.frame(0.);
    rt.settle_all();
    let (x, y) = rt
        .find("session-diff-line-4")
        .ok_or("missing visible line")?;
    HIGHLIGHTS.with_borrow_mut(Vec::clear);
    for _ in 0..15 {
        rt.wheel(x, y, -120.);
        rt.frame(1. / 60.);
    }
    for _ in 0..60 {
        rt.frame(1. / 60.);
    }
    rt.settle_all();
    assert!(rt.find("session-diff-line-0").is_none());
    let highlighted = HIGHLIGHTS.with_borrow(Vec::len);
    assert!(
        highlighted > 0 && highlighted < 200,
        "highlighted {highlighted} lines"
    );
    let mounted = |rt: &Runtime<State>| {
        rt.elements()
            .into_iter()
            .filter_map(|element| {
                element
                    .key
                    .as_deref()?
                    .strip_prefix("session-diff-line-")?
                    .parse::<usize>()
                    .ok()
            })
            .collect::<std::collections::BTreeSet<_>>()
    };
    let before = mounted(&rt);
    HIGHLIGHTS.with_borrow_mut(Vec::clear);
    rt.update(|s, _| s.home.detail.changes.total.added += 1);
    rt.frame(0.);
    let after = mounted(&rt);
    let highlighted = HIGHLIGHTS.take();
    assert!(
        highlighted
            .iter()
            .all(|index| !before.contains(index) && after.contains(index)),
        "before {before:?} after {after:?} highlighted {highlighted:?}"
    );
    Ok(())
}

mod scroll;
