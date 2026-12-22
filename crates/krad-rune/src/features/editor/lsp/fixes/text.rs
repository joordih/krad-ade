use krad_lsp::lsp_types::{Position, TextEdit};
use std::{cmp::Ordering, ops::Range};

const LINE_BREAK: char = '\n';
const CARRIAGE_RETURN: char = '\r';

fn lines(text: &str) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let mut start = 0;
    for (index, _) in text.match_indices(LINE_BREAK) {
        let end = if text[..index].ends_with(CARRIAGE_RETURN) {
            index - CARRIAGE_RETURN.len_utf8()
        } else {
            index
        };
        lines.push(start..end);
        start = index + LINE_BREAK.len_utf8();
    }
    lines.push(start..text.len());
    lines
}

fn offset(text: &str, lines: &[Range<usize>], at: Position) -> Option<usize> {
    let line = lines.get(usize::try_from(at.line).ok()?)?;
    let wanted = usize::try_from(at.character).ok()?;
    let mut units = 0;
    for (index, character) in text[line.clone()].char_indices() {
        match units.cmp(&wanted) {
            Ordering::Equal => return Some(line.start + index),
            Ordering::Greater => return None,
            Ordering::Less => units += character.len_utf16(),
        }
    }
    (units == wanted).then_some(line.end)
}

pub(super) fn apply(text: &str, edits: &[TextEdit]) -> Option<String> {
    let lines = lines(text);
    let mut placed = edits
        .iter()
        .map(|edit| {
            let start = offset(text, &lines, edit.range.start)?;
            let end = offset(text, &lines, edit.range.end)?;
            (start <= end).then_some((start..end, edit.new_text.as_str()))
        })
        .collect::<Option<Vec<_>>>()?;
    placed.sort_by_key(|(range, _)| (range.start, range.end));
    if placed
        .windows(2)
        .any(|pair| pair[0].0.end > pair[1].0.start)
    {
        return None;
    }
    let mut edited = String::with_capacity(text.len());
    let mut kept = 0;
    for (range, new_text) in placed {
        edited.push_str(&text[kept..range.start]);
        edited.push_str(new_text);
        kept = range.end;
    }
    edited.push_str(&text[kept..]);
    Some(edited)
}
