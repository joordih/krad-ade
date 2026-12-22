use crate::ui::tokens::{ink, FG};
use rune::{Color, Link, LinkPaint, Span};
use std::ops::Range;

const CODE_INK: u32 = 0xdb_dbdb;
const LINK_INK: u32 = 0x87_bde8;
const CODE_RADIUS: f32 = 3.;
const CODE_FILL_ALPHA: f32 = 0.08;
const MARKS: [char; 7] = ['`', '*', '_', '\\', '~', '[', '!'];
const STRIKE: &str = "~~";
const STRONG_EMPHASIS: &str = "***";
const SCHEMES: [&str; 2] = ["https://", "http://"];
const AFTER_URL: [char; 10] = ['.', ',', ';', ':', '!', '?', ')', ']', '\'', '"'];

#[derive(Clone, Debug, Default)]
pub(crate) struct Inline {
    pub(crate) text: String,
    pub(crate) spans: Vec<Span>,
    pub(crate) links: Vec<(Range<usize>, String)>,
    pub(crate) strikes: Vec<Range<usize>>,
}

pub(crate) fn link_ink() -> Color {
    ink(LINK_INK)
}

pub(crate) fn is_url(target: &str) -> bool {
    SCHEMES.iter().any(|scheme| target.starts_with(scheme))
}

pub(crate) fn link(range: Range<usize>, target: &str) -> Link {
    Link::new(range, target).hover(LinkPaint::new().underline(link_ink()))
}

fn emphasis(input: &str, marker: char, prev: Option<char>) -> Option<(&str, &str)> {
    let word_boundary = marker == '_';
    if word_boundary && prev.is_some_and(char::is_alphanumeric) {
        return None;
    }
    let after = input.strip_prefix(marker)?;
    let first = after.chars().next()?;
    if first == marker || first.is_whitespace() {
        return None;
    }
    for (at, ch) in after.char_indices() {
        if ch == '\n' {
            return None;
        }
        if ch != marker {
            continue;
        }
        let inner = &after[..at];
        let rest = &after[at + ch.len_utf8()..];
        if inner.ends_with(char::is_whitespace) || rest.starts_with(marker) {
            continue;
        }
        if word_boundary && rest.starts_with(char::is_alphanumeric) {
            continue;
        }
        return Some((inner, rest));
    }
    None
}

fn strong(input: &str) -> Option<(&str, &str)> {
    let marker = ["**", "__"]
        .into_iter()
        .find(|marker| input.starts_with(marker))?;
    let after = &input[marker.len()..];
    let (inner, rest) = after.split_once(marker)?;
    let solid = !inner.is_empty()
        && !inner.contains('\n')
        && !inner.starts_with(char::is_whitespace)
        && !inner.ends_with(char::is_whitespace);
    solid.then_some((inner, rest))
}

fn inline_code(input: &str) -> Option<(&str, &str)> {
    let (snippet, rest) = input.strip_prefix('`')?.split_once('`')?;
    (!snippet.is_empty() && !snippet.contains('\n')).then_some((snippet, rest))
}

fn code_span(start: usize, end: usize, code_size: f32) -> Span {
    Span::new(start, end)
        .mono()
        .size(code_size)
        .color(ink(CODE_INK))
        .bg(crate::ui::theme::wash().alpha(CODE_FILL_ALPHA), CODE_RADIUS)
}

fn wrapped<'a>(input: &'a str, marker: &str) -> Option<(&'a str, &'a str)> {
    let (inner, rest) = input.strip_prefix(marker)?.split_once(marker)?;
    let solid = !inner.is_empty()
        && !inner.contains('\n')
        && !inner.starts_with(char::is_whitespace)
        && !inner.ends_with(char::is_whitespace);
    solid.then_some((inner, rest))
}

fn labelled(input: &str) -> Option<(&str, &str, &str)> {
    let input = input.strip_prefix('!').unwrap_or(input);
    let after = input.strip_prefix('[')?;
    let mut depth = 0_usize;
    let close = after.char_indices().find_map(|(at, ch)| {
        match ch {
            '[' => depth += 1,
            ']' if depth == 0 => return Some(at),
            ']' => depth -= 1,
            _ => {}
        }
        None
    })?;
    let label = &after[..close];
    let target = after[close + 1..].strip_prefix('(')?;
    let mut depth = 0_usize;
    let end = target.char_indices().find_map(|(at, ch)| {
        match ch {
            '(' => depth += 1,
            ')' if depth == 0 => return Some(at),
            ')' => depth -= 1,
            _ => {}
        }
        None
    })?;
    let rest = &target[end + 1..];
    let target = target[..end].split_whitespace().next()?;
    let target = target.trim_start_matches('<').trim_end_matches('>');
    (!label.trim().is_empty() && !target.is_empty()).then_some((label, target, rest))
}

impl Inline {
    pub(crate) fn parse(input: &str, code_size: f32) -> Self {
        let mut inline = Self::read(input, code_size);
        inline.find_urls();
        inline
    }

    fn append(&mut self, inner: Self, style: impl Fn(Span) -> Span) {
        let offset = self.text.len();
        let mut end = 0;
        for span in inner.spans {
            let range = span.start as usize..span.end as usize;
            if range.start > end {
                self.spans
                    .push(style(Span::new(offset + end, offset + range.start)));
            }
            end = range.end;
            let moved = Span::new(offset + range.start, offset + range.end);
            self.spans.push(style(Span {
                start: moved.start,
                end: moved.end,
                ..span
            }));
        }
        if inner.text.len() > end {
            self.spans
                .push(style(Span::new(offset + end, offset + inner.text.len())));
        }
        let moved = |range: Range<usize>| offset + range.start..offset + range.end;
        self.strikes.extend(inner.strikes.into_iter().map(moved));
        self.links.extend(
            inner
                .links
                .into_iter()
                .map(|(range, target)| (moved(range), target)),
        );
        self.text.push_str(&inner.text);
    }

    fn mark<'a>(&mut self, input: &'a str, code_size: f32) -> Option<&'a str> {
        let start = self.text.len();
        let previous = self.text.chars().next_back();
        let read = |inner| Self::read(inner, code_size);
        if let Some((snippet, rest)) = inline_code(input) {
            self.text.push_str(snippet);
            self.spans
                .push(code_span(start, self.text.len(), code_size));
            return Some(rest);
        }
        if let Some((inner, rest)) = wrapped(input, STRONG_EMPHASIS) {
            self.append(read(inner), |span| span.bold().italic().color(ink(FG)));
            return Some(rest);
        }
        if let Some((inner, rest)) = strong(input) {
            self.append(read(inner), |span| span.bold().color(ink(FG)));
            return Some(rest);
        }
        if let Some((inner, rest)) =
            emphasis(input, '*', previous).or_else(|| emphasis(input, '_', previous))
        {
            self.append(read(inner), Span::italic);
            return Some(rest);
        }
        if let Some((inner, rest)) = wrapped(input, STRIKE) {
            self.append(read(inner), |span| span);
            self.strikes.push(start..self.text.len());
            return Some(rest);
        }
        if let Some((label, target, rest)) = labelled(input) {
            let mut inner = read(label);
            inner.links.clear();
            self.append(inner, |span| span.color(link_ink()));
            self.links.push((start..self.text.len(), target.to_owned()));
            return Some(rest);
        }
        let escaped = input
            .strip_prefix('\\')
            .and_then(|rest| rest.chars().next())
            .filter(char::is_ascii_punctuation)?;
        self.text.push(escaped);
        Some(&input[1 + escaped.len_utf8()..])
    }

    fn read(mut input: &str, code_size: f32) -> Self {
        let mut inline = Self::default();
        while let Some(at) = input.find(MARKS) {
            inline.text.push_str(&input[..at]);
            input = &input[at..];
            input = inline.mark(input, code_size).unwrap_or_else(|| {
                let len = input.chars().next().map_or(1, char::len_utf8);
                inline.text.push_str(&input[..len]);
                &input[len..]
            });
        }
        inline.text.push_str(input);
        inline
    }

    fn find_urls(&mut self) {
        let mut found = Vec::new();
        let mut from = 0;
        while let Some(at) = SCHEMES
            .iter()
            .filter_map(|scheme| self.text[from..].find(scheme))
            .min()
        {
            let start = from + at;
            let tail = &self.text[start..];
            let end = tail
                .find(|ch: char| ch.is_whitespace() || matches!(ch, '<' | '>' | '|'))
                .unwrap_or(tail.len());
            let url = tail[..end].trim_end_matches(AFTER_URL);
            let range = start..start + url.len();
            from = start + end;
            let is_taken = self
                .links
                .iter()
                .any(|(link, _)| link.start < range.end && range.start < link.end)
                || self.spans.iter().any(|span| {
                    span.mono
                        && (span.start as usize) < range.end
                        && range.start < span.end as usize
                });
            if !is_taken && !SCHEMES.contains(&url) {
                found.push((range, url.to_owned()));
            }
        }
        for (range, _) in &found {
            let overlaps = self
                .spans
                .iter()
                .any(|span| (span.start as usize) < range.end && range.start < span.end as usize);
            if !overlaps {
                self.spans
                    .push(Span::new(range.start, range.end).color(link_ink()));
            }
        }
        self.spans.sort_by_key(|span| span.start);
        self.links.extend(found);
        self.links.sort_by_key(|(range, _)| range.start);
    }
}

#[cfg(test)]
mod tests {
    use super::Inline;

    fn parse_inline_code(input: &str) -> (String, Vec<rune::Span>) {
        let inline = Inline::parse(input, 13.);
        (inline.text, inline.spans)
    }

    #[test]
    fn bold_markers_disappear_and_style_the_words_they_wrap() {
        let (display, spans) = parse_inline_code("Press **Cmd+K** to search");
        assert_eq!(display, "Press Cmd+K to search");
        assert_eq!(spans.len(), 1);
        assert_eq!((spans[0].start, spans[0].end), (6, 11));
        assert!(spans[0].weight.is_some());
        assert!(!spans[0].mono);
    }

    #[test]
    fn bold_code_keeps_both_the_weight_and_the_mono_face() {
        let (display, spans) = parse_inline_code("Run **`cargo check`** first");
        assert_eq!(display, "Run cargo check first");
        assert!(spans[0].weight.is_some() && spans[0].mono);
    }

    #[test]
    fn code_inside_a_bold_title_loses_its_marks_and_keeps_both_styles() {
        let (display, spans) = parse_inline_code("**Tests in `crates/<name>` first**");
        assert_eq!(display, "Tests in crates/<name> first");
        let ranges: Vec<_> = spans.iter().map(|span| (span.start, span.end)).collect();
        assert_eq!(ranges, [(0, 9), (9, 22), (22, 28)]);
        assert!(spans.iter().all(|span| span.weight.is_some()));
        assert_eq!(
            spans.iter().map(|span| span.mono).collect::<Vec<_>>(),
            [false, true, false]
        );
    }

    #[test]
    fn italics_take_stars_and_underscores_at_word_boundaries() {
        let (display, spans) = parse_inline_code("An *important* and _subtle_ point");
        assert_eq!(display, "An important and subtle point");
        assert_eq!(spans.len(), 2);
        assert!(spans.iter().all(|span| span.italic));
    }

    #[test]
    fn identifiers_arithmetic_and_open_markers_stay_literal() {
        for source in [
            "call snake_case_name now",
            "2 * 3 * 4",
            "**not closed",
            "a ** b ** c",
            "*across\nlines*",
        ] {
            let (display, spans) = parse_inline_code(source);
            assert_eq!(display, source);
            assert_eq!(spans.len(), 0, "{source}");
        }
    }

    #[test]
    fn escaped_punctuation_shows_the_character_without_the_backslash() {
        let (display, spans) = parse_inline_code(r"Literal \*stars\* and C:\path");
        assert_eq!(display, r"Literal *stars* and C:\path");
        assert_eq!(spans.len(), 0);
    }

    #[test]
    fn inline_code_wins_over_emphasis_markers_inside_it() {
        let (display, spans) = parse_inline_code("Use `**kwargs` here");
        assert_eq!(display, "Use **kwargs here");
        assert_eq!(spans.len(), 1);
        assert!(spans[0].mono);
    }

    #[test]
    fn links_show_their_label_and_keep_their_target() {
        let inline = Inline::parse(
            "See [the **docs**](https://a.dev/x_(y) \"Docs\") and https://b.dev/z.",
            13.,
        );
        assert_eq!(inline.text, "See the docs and https://b.dev/z.");
        assert_eq!(
            inline.links,
            [
                (4..12, "https://a.dev/x_(y)".to_owned()),
                (17..32, "https://b.dev/z".to_owned()),
            ]
        );
        let inline = Inline::parse("`https://a.dev` [ ] a[0](x) [open](htt", 13.);
        assert_eq!(inline.text, "https://a.dev [ ] a0 [open](htt");
        assert_eq!(inline.links, [(19..20, "x".to_owned())]);
    }

    #[test]
    fn struck_words_and_bold_italics_lose_their_marks() {
        let inline = Inline::parse("~~old~~ ***new*** ~5", 13.);
        assert_eq!(inline.text, "old new ~5");
        assert_eq!(inline.strikes.first(), Some(&(0..3)));
        assert!(inline
            .spans
            .iter()
            .any(|span| span.start == 4 && span.weight.is_some() && span.italic));
    }
}
