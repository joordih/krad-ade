use crate::ui::tokens::{ink, FG};
use rune::{Color, El, Icon, InlineIcon, PillStyle, TextEdit};
use std::ops::Range;

const OPENING: &str = "[Image #";
const NAMED: &str = ": ";
const CLOSING: char = ']';
const NAME_LENGTH: usize = 40;
const NAME_TAIL: usize = 8;
const ICON_SIZE: f32 = 14.;
const ICON_GAP: f32 = 4.;

static IMAGE: Icon = Icon {
    name: "chat-image",
    view: 16.,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round" d="M2 3h12v10H2zM2 11l3.5-3.5L9 11l2-2 3 3M10.5 6h.01"/>"#,
};

pub(super) struct Token<'a> {
    pub(super) range: Range<usize>,
    number: usize,
    pub(super) name: &'a str,
}

pub(super) fn tokens(text: &str) -> impl Iterator<Item = Token<'_>> {
    text.match_indices(OPENING).filter_map(move |(start, _)| {
        let inside = &text[start + OPENING.len()..];
        let end = inside.find(CLOSING)?;
        let (number, name) = inside[..end].split_once(NAMED)?;
        let is_name = !name.is_empty() && !name.contains(['\n', '[']);
        Some(Token {
            range: start..start + OPENING.len() + end + CLOSING.len_utf8(),
            number: number.parse().ok()?,
            name: is_name.then_some(name)?,
        })
    })
}

fn shown_name(name: &str) -> String {
    let clean: Vec<char> = name
        .chars()
        .map(|letter| match letter {
            '[' => '(',
            CLOSING => ')',
            letter => letter,
        })
        .collect();
    if clean.len() <= NAME_LENGTH {
        return clean.into_iter().collect();
    }
    let (head, tail) = (NAME_LENGTH - NAME_TAIL - 1, clean.len() - NAME_TAIL);
    clean[..head]
        .iter()
        .chain(['…'].iter())
        .chain(&clean[tail..])
        .collect()
}

pub(crate) fn insert(draft: &mut TextEdit, id: &str, name: &str) {
    draft.undo_group(|draft| {
        let (_, at) = draft.range();
        draft.set_caret(at);
        let before = draft.text[..at].chars().next_back();
        if before.is_some_and(|letter| !letter.is_whitespace()) {
            draft.insert(" ");
        }
        draft.insert_pill(id, &shown_name(name));
        let after = draft.text[draft.focus..].chars().next();
        if !after.is_some_and(char::is_whitespace) {
            draft.insert(" ");
        }
    });
}

pub(crate) fn remove(draft: &mut TextEdit, id: &str) {
    let ranges: Vec<Range<usize>> = draft
        .pills()
        .filter(|(_, pill)| *pill == id)
        .map(|(range, _)| range)
        .collect();
    draft.undo_group(|draft| {
        for range in ranges.into_iter().rev() {
            cut(draft, &range);
        }
    });
}

fn cut(draft: &mut TextEdit, range: &Range<usize>) {
    let is_spaced = draft.text[range.end..].starts_with(' ');
    draft.set_selection(range.start, range.end + usize::from(is_spaced));
    draft.insert("");
}

pub(crate) fn ids(draft: &TextEdit) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for (_, id) in draft.pills() {
        if !found.iter().any(|kept| kept == id) {
            found.push(id.to_owned());
        }
    }
    found
}

pub(crate) fn name<'a>(draft: &'a TextEdit, id: &str) -> Option<&'a str> {
    draft
        .pills()
        .find(|(_, pill)| *pill == id)
        .map(|(range, _)| &draft.text[range])
}

pub(crate) fn outgoing(draft: &TextEdit) -> String {
    let ids = ids(draft);
    let mut text = String::with_capacity(draft.text.len());
    let mut at = 0;
    for (range, id) in draft.pills() {
        let number = ids.iter().take_while(|kept| *kept != id).count() + 1;
        text.push_str(&draft.text[at..range.start]);
        text.push_str(OPENING);
        text.push_str(&number.to_string());
        text.push_str(NAMED);
        text.push_str(&draft.text[range.clone()]);
        text.push(CLOSING);
        at = range.end;
    }
    text.push_str(&draft.text[at..]);
    text
}

fn numbered(draft: &TextEdit, number: usize) -> Option<(Range<usize>, String)> {
    tokens(&draft.text)
        .find(|token| token.number == number)
        .map(|token| (token.range, token.name.to_owned()))
}

pub(super) fn fill(draft: &mut TextEdit, number: usize, id: &str) -> bool {
    let Some((range, name)) = numbered(draft, number) else {
        return false;
    };
    draft.replace_with_pill(range, id, &name);
    draft.set_caret(draft.text.len());
    true
}

pub(super) fn drop_number(draft: &mut TextEdit, number: usize) {
    if let Some((range, _)) = numbered(draft, number) {
        cut(draft, &range);
    }
}

pub(crate) fn append(draft: &mut TextEdit, text: &str) {
    draft.set_caret(draft.text.len());
    draft.insert(text);
}

pub(crate) fn field(input: El) -> El {
    input.pill_style(|_| {
        PillStyle::new()
            .bg(Color::TRANSPARENT)
            .fg(ink(FG))
            .icon(crate::ui::glyphs::Glyph::Image.or(&IMAGE))
            .pad_x(1.)
    })
}

pub(super) fn glyph() -> InlineIcon {
    InlineIcon::glyph(crate::ui::glyphs::Glyph::Image.or(&IMAGE))
        .size(ICON_SIZE)
        .gap(ICON_GAP)
        .color(ink(FG))
}

#[cfg(test)]
mod tests;
