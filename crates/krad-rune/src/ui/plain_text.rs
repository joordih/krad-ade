pub(crate) const TITLE_CHARS: usize = 80;
const TEXT_CHARS: usize = 400;
const ELLIPSIS: char = '…';
const DIRECTION_MARKS: [std::ops::RangeInclusive<char>; 3] = [
    '\u{200e}'..='\u{200f}',
    '\u{202a}'..='\u{202e}',
    '\u{2066}'..='\u{2069}',
];

fn plain(text: &str, max: usize) -> String {
    let flat: String = text
        .chars()
        .filter(|ch| !DIRECTION_MARKS.iter().any(|marks| marks.contains(ch)))
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    let trimmed = flat.trim();
    let mut shown: String = trimmed.chars().take(max).collect();
    if shown.len() < trimmed.len() {
        shown.push(ELLIPSIS);
    }
    shown
}

pub(crate) fn plain_title(text: &str) -> String {
    plain(text, TITLE_CHARS)
}

pub(crate) fn plain_text(text: &str) -> String {
    plain(text, TEXT_CHARS)
}
