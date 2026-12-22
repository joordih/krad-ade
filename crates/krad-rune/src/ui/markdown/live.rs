use super::table::{is_row, opens_row};
use std::borrow::Cow;

const CODE: &str = "`";
const STRONG: &str = "**";
const FENCES: [&str; 2] = ["```", "~~~"];
const LINK_TARGET: &str = "](";

fn is_in_fence(text: &str) -> bool {
    let mut open: Option<&str> = None;
    for line in text.lines() {
        let line = line.trim_start();
        match open {
            Some(mark) if line.starts_with(mark) => open = None,
            Some(_) => {}
            None => open = FENCES.into_iter().find(|mark| line.starts_with(mark)),
        }
    }
    open.is_some()
}

fn without_open_table(text: &str) -> &str {
    let start = text
        .trim_end_matches('\n')
        .rfind('\n')
        .map_or(0, |at| at + 1);
    let last = &text[start..];
    let above = text[..start].lines().next_back().unwrap_or_default();
    if !opens_row(last) {
        return text;
    }
    if !is_row(above) {
        return &text[..start];
    }
    let divides = last
        .chars()
        .all(|ch| matches!(ch, '|' | ':' | '-' | ' ' | '\n'));
    let before = text[..start].trim_end_matches('\n');
    let header = before.rfind('\n').map_or(0, |at| at + 1);
    let opens_table = !text[..header].lines().next_back().is_some_and(is_row);
    if divides && opens_table && !last.ends_with('\n') {
        &text[..header]
    } else {
        text
    }
}

fn closed<'a>(line: &'a str, mark: &str) -> Cow<'a, str> {
    if line.matches(mark).count() % 2 == 0 {
        return line.into();
    }
    match line.strip_suffix(mark) {
        Some(before) => before.into(),
        None => format!("{line}{mark}").into(),
    }
}

fn without_open_link(line: &str) -> &str {
    let Some(at) = line.rfind(LINK_TARGET) else {
        return line;
    };
    if line[at..].contains(')') {
        return line;
    }
    let label = line[..at].rfind('[').unwrap_or(at);
    line[..label].trim_end_matches('!')
}

pub(crate) fn settled(text: &str) -> Cow<'_, str> {
    if is_in_fence(text) {
        return text.into();
    }
    let text = without_open_table(text);
    let start = text.rfind('\n').map_or(0, |at| at + 1);
    let (before, line) = text.split_at(start);
    let line = without_open_link(line);
    let coded = closed(line, CODE);
    let whole = if coded.matches(CODE).count() == 0 {
        closed(&coded, STRONG).into_owned()
    } else {
        coded.into_owned()
    };
    format!("{before}{whole}").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_marks_close_until_their_end_arrives() {
        assert_eq!(settled("Run `cargo che"), "Run `cargo che`");
        assert_eq!(settled("A **bold wor"), "A **bold wor**");
        assert_eq!(settled("A **"), "A ");
        assert_eq!(settled("Done `x` and **y**"), "Done `x` and **y**");
        assert_eq!(settled("See [the docs](https://exa"), "See ");
        assert_eq!(settled("See [a](b) now"), "See [a](b) now");
    }

    #[test]
    fn a_table_waits_for_its_divider_and_then_grows_by_rows() {
        assert_eq!(settled("Crates:\n| a | b"), "Crates:\n");
        assert_eq!(settled("Crates:\n| a | b |\n|--"), "Crates:\n");
        let table = "Crates:\n| a | b |\n|---|---|\n| 1 | 2";
        assert_eq!(settled(table), table);
    }

    #[test]
    fn code_still_streaming_is_left_alone() {
        let source = "```sh\necho `date | wc";
        assert_eq!(settled(source), source);
    }
}
