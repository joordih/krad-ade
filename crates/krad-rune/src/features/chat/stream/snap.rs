const LONGEST_WORD: usize = 16;
const LONGEST_ROW: usize = 280;
const LONGEST_NUMBER: usize = 4;
const FENCES: [&str; 2] = ["```", "~~~"];
const MARKS: [char; 8] = ['#', '`', '~', '-', '*', '+', '>', '_'];

const fn ends_word(ch: char) -> bool {
    ch.is_whitespace() || matches!(ch, '.' | ',' | '!' | '?' | ';' | ':' | ')' | ']')
}

fn at_word(text: &str, end: usize) -> usize {
    let is_between = text[end..].chars().next().is_none_or(char::is_whitespace);
    if is_between {
        return end;
    }
    let word = text[..end]
        .char_indices()
        .rev()
        .find(|(_, ch)| ends_word(*ch))
        .map_or(0, |(at, ch)| at + ch.len_utf8());
    if end - word < LONGEST_WORD {
        word
    } else {
        end
    }
}

fn line_start(text: &str) -> usize {
    text.rfind('\n').map_or(0, |at| at + 1)
}

fn is_open_row(line: &str) -> bool {
    line.trim_start().starts_with('|') && line.len() < LONGEST_ROW
}

fn only_opens_a_block(line: &str) -> bool {
    let number = line.strip_suffix(['.', ')']).unwrap_or(line);
    let is_number = !number.is_empty()
        && number.len() <= LONGEST_NUMBER
        && number.bytes().all(|b| b.is_ascii_digit());
    let opens_fence = FENCES.iter().any(|mark| line.starts_with(mark)) && !line.contains(' ');
    is_number || opens_fence || MARKS.iter().any(|mark| line.chars().all(|ch| ch == *mark))
}

pub(super) fn visible(text: &str, end: usize, holds_rows: bool) -> usize {
    let mut end = at_word(text, text.floor_char_boundary(end));
    if holds_rows {
        let start = line_start(&text[..end]);
        if is_open_row(&text[start..end]) {
            end = start.saturating_sub(1);
        }
    }
    loop {
        let shown = text[..end].trim_end();
        let start = line_start(shown);
        if shown.is_empty() || !only_opens_a_block(shown[start..].trim()) {
            return shown.len();
        }
        end = start;
    }
}

#[cfg(test)]
mod tests {
    use super::visible;

    fn shown(text: &str, end: usize) -> &str {
        &text[..visible(text, end, true)]
    }

    #[test]
    fn text_shows_by_whole_words_unless_one_is_too_long() {
        assert_eq!(shown("Hola 🌍 abc", 7), "Hola");
        assert_eq!(shown("Hola 🌍 abc", 11), "Hola 🌍");
        assert_eq!(shown("Hola 🌍 abc", 13), "Hola 🌍 abc");
        assert_eq!(shown(&"a".repeat(60), 20).len(), 20);
    }

    #[test]
    fn a_block_waits_for_its_first_word() {
        for text in [
            "Steps:\n\n1. ",
            "Steps:\n\n- ",
            "Steps:\n\n## ",
            "Steps:\n\n```rust",
        ] {
            assert_eq!(shown(text, text.len()), "Steps:", "{text}");
        }
        let code = "Steps:\n\n```rust\nlet a";
        assert_eq!(shown(code, code.len()), code);
    }

    #[test]
    fn a_table_row_waits_until_it_is_whole_or_the_text_goes_quiet() {
        let text = "| a | b |\n|---|---|\n| 1 | 2";
        assert_eq!(shown(text, text.len()), "| a | b |\n|---|---|");
        assert_eq!(visible(text, text.len(), false), text.len());
        let whole = format!("{text} |\n");
        assert_eq!(shown(&whole, whole.len()), whole.trim_end());
    }

    #[test]
    fn what_shows_never_shrinks_as_more_is_let_through() {
        let text = include_str!("../../../scenes/answer.md");
        let mut before = 0;
        for end in 0..=text.len() {
            let now = visible(text, end, true);
            assert!(now >= before, "{end}: {:?}", &text[..end.min(before)]);
            before = now;
        }
    }
}
