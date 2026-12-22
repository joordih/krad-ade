use super::*;
#[test]
fn file_find_wraps_and_resets_the_index_when_the_query_changes() {
    let lines = ["one one", "", "two one"];
    let mut find = Find::new("one");
    for (back, line, byte) in [(true, 2, 4), (false, 0, 0), (false, 0, 4), (true, 0, 0)] {
        find.advance(|i| lines.get(i).copied(), Version::Preview, back);
        assert_eq!(find.count, 3);
        assert_eq!(
            find.current.as_ref().map(|h| (h.line, h.bytes.start)),
            Some((line, byte))
        );
    }
    find.query.replace_text("two");
    find.advance(|i| lines.get(i).copied(), Version::Preview, false);
    assert_eq!(find.status(), "1 / 1");
    find.query.replace_text("");
    find.advance(|i| lines.get(i).copied(), Version::Preview, false);
    assert!(find.current.is_none());
    assert_eq!(find.count, 0);
    find.query.replace_text("missing");
    find.advance(|i| lines.get(i).copied(), Version::Preview, false);
    assert_eq!(find.status(), "No matches");
}

#[test]
fn cycling_a_large_preview_only_visits_nearby_lines() {
    let calls = std::cell::Cell::new(0);
    let source = |line: usize| {
        calls.set(calls.get() + 1);
        (line < 100_000).then_some("é🦀")
    };
    let mut find = Find::new("🦀");
    find.advance(source, Version::Preview, false);
    assert_eq!(find.count, 100_000);
    assert_eq!(find.anchors.len(), 100_000_usize.div_ceil(MATCH_STRIDE));
    for (back, line) in [(true, 99_999), (false, 0), (false, 1), (true, 0)] {
        calls.set(0);
        find.advance(source, Version::Preview, back);
        assert!(calls.get() <= LINE_STRIDE);
        assert_eq!(
            find.current.as_ref().map(|h| (h.line, h.bytes.clone())),
            Some((line, 2..6))
        );
    }
}

#[test]
fn repeated_matches_across_anchors_keep_non_overlapping_byte_ranges() {
    let mut edit = TextEdit::new("é");
    edit.replace_text(format!("é{}\n{}", "a".repeat(301), "a".repeat(5)));
    let mut find = Find::new("aa");
    let matches = edit
        .text
        .match_indices("aa")
        .map(|(i, _)| i..i + 2)
        .collect::<Vec<_>>();
    for hit in matches.iter().chain(matches.iter().rev().skip(1)) {
        let back = find
            .current
            .as_ref()
            .is_some_and(|h| h.bytes.start > hit.start);
        find.advance_draft(&edit, back);
        assert_eq!(find.current.as_ref().map(|h| &h.bytes), Some(hit));
    }
    edit.replace_text("AAaa");
    find.advance_draft(&edit, false);
    assert_eq!(find.count, 1);
    assert_eq!(find.current.as_ref().map(|h| h.bytes.clone()), Some(2..4));
    let other = TextEdit::new("aaaa");
    find.advance_draft(&other, true);
    assert_eq!(find.status(), "2 / 2");
}

#[test]
fn refreshing_a_preview_invalidates_its_index_without_losing_the_query() -> Result<(), &'static str>
{
    let mut editor = Model::default();
    let mut find = Find::new("x");
    find.advance(|i| (i == 0).then_some("xx"), Version::Preview, false);
    editor.find = Some(find);
    editor.invalidate_preview_search();
    let find = editor.find.as_mut().ok_or("lost search")?;
    assert_eq!(find.status(), "Enter to find");
    find.advance(|i| (i == 0).then_some("yx"), Version::Preview, false);
    assert_eq!(find.status(), "1 / 1");
    assert_eq!(find.current.as_ref().map(|h| h.bytes.clone()), Some(1..2));
    Ok(())
}
