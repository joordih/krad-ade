mod rows;
use super::{
    c, col, el, font, line, row, text, El, Family, Heading, BODY, FG, INSET, MUTED, SELECTED, SUB,
};
use super::{Model, State};
use rune::{Link, LinkPaint, Span};

const FENCES: [&str; 2] = ["```", "~~~"];
const BULLETS: [&str; 3] = ["- ", "* ", "+ "];
const ACCENT: u32 = 0xc3_d4_fd;
const UNRESOLVED_WIKI: u32 = 0xa2_bc_ff;
const UNRESOLVED_ALPHA: f32 = 0.65;
const CODE_KEYWORD: u32 = 0xf7_99_c6;
const CODE_TYPE: u32 = 0x9e_99_f7;
const CODE_STRING: u32 = 0x6b_d5_86;
const CODE_NUMBER: u32 = 0xa2_bc_ff;
const TEXT: f32 = 14.;
const CODE: f32 = 13.;
const LEADING: f32 = 24.;
const H1_SIZE: f32 = 24.;
const H1_LEADING: f32 = 32.;
const H2_SIZE: f32 = 18.;
const H2_LEADING: f32 = 26.;
const H3_SIZE: f32 = 15.;
const H3_LEADING: f32 = 22.;
const KEYWORDS: &[&str] = &[
    "as",
    "async",
    "await",
    "break",
    "class",
    "const",
    "continue",
    "crate",
    "def",
    "default",
    "dyn",
    "else",
    "enum",
    "export",
    "extern",
    "false",
    "fn",
    "for",
    "from",
    "function",
    "if",
    "impl",
    "import",
    "in",
    "interface",
    "let",
    "loop",
    "match",
    "mod",
    "move",
    "mut",
    "new",
    "pub",
    "ref",
    "return",
    "self",
    "Self",
    "static",
    "struct",
    "super",
    "switch",
    "this",
    "trait",
    "true",
    "try",
    "type",
    "unsafe",
    "use",
    "var",
    "where",
    "while",
    "yield",
];
const PRIMITIVE_TYPES: &[&str] = &[
    "bool", "char", "f32", "f64", "i8", "i16", "i32", "i64", "i128", "isize", "str", "u8", "u16",
    "u32", "u64", "u128", "usize", "void", "number", "string", "boolean",
];

#[derive(Debug)]
pub(super) struct Inline {
    value: String,
    spans: Vec<Span>,
    links: Vec<Link>,
}

fn parse_italic(
    input: &str,
    marker: char,
    word_boundary: bool,
    prev: Option<char>,
) -> Option<(&str, &str)> {
    if word_boundary && prev.is_some_and(char::is_alphanumeric) {
        return None;
    }
    let after = input.strip_prefix(marker)?;
    let first = after.chars().next()?;
    if first == marker || first.is_whitespace() {
        return None;
    }
    for (idx, ch) in after.char_indices() {
        if ch != marker || idx == 0 {
            continue;
        }
        let inner = &after[..idx];
        let rest = &after[idx + ch.len_utf8()..];
        if inner.chars().last().is_some_and(char::is_whitespace) {
            continue;
        }
        if word_boundary && rest.chars().next().is_some_and(char::is_alphanumeric) {
            continue;
        }
        return Some((inner, rest));
    }
    None
}

impl Inline {
    pub(super) fn parse(mut input: &str) -> Self {
        let mut value = String::with_capacity(input.len());
        let mut spans = Vec::new();
        let mut links = Vec::new();
        while let Some(at) = input.find(['`', '*', '_', '[']) {
            value.push_str(&input[..at]);
            input = &input[at..];
            let start = value.len();
            let prev = value.chars().last();
            if let Some((code, rest)) = input.strip_prefix('`').and_then(|v| v.split_once('`')) {
                value.push_str(code);
                spans.push(
                    Span::new(start, value.len())
                        .mono()
                        .size(CODE)
                        .bg(c(SELECTED), 2.)
                        .color(c(FG)),
                );
                input = rest;
            } else if let Some((strong, rest)) = input
                .strip_prefix("**")
                .and_then(|v| v.split_once("**"))
                .or_else(|| input.strip_prefix("__").and_then(|v| v.split_once("__")))
            {
                let code = strong.strip_prefix('`').and_then(|v| v.strip_suffix('`'));
                value.push_str(code.unwrap_or(strong));
                let span = Span::new(start, value.len()).bold().color(c(FG));
                spans.push(if code.is_some() {
                    span.mono().size(CODE)
                } else {
                    span
                });
                input = rest;
            } else if let Some((em, rest)) = parse_italic(input, '*', false, prev)
                .or_else(|| parse_italic(input, '_', true, prev))
            {
                value.push_str(em);
                spans.push(Span::new(start, value.len()).italic());
                input = rest;
            } else if let Some((name, rest)) = link(input) {
                value.push_str(name);
                let source = &input[..input.len() - rest.len()];
                if !name.is_empty()
                    && krad_domain::note_links(source)
                        .first()
                        .is_some_and(|link| !link.is_external())
                {
                    links.push(
                        Link::new(start..value.len(), source)
                            .hover(LinkPaint::new().underline(c(ACCENT))),
                    );
                }
                input = rest;
            } else {
                let len = input.chars().next().map_or(1, char::len_utf8);
                value.push_str(&input[..len]);
                input = &input[len..];
            }
        }
        value.push_str(input);
        Self {
            value,
            spans,
            links,
        }
    }

    pub(super) fn bind(&mut self, model: &Model) {
        let mut resolved = Vec::with_capacity(self.links.len());
        for link in self.links.drain(..) {
            if model.destination(&link.id).is_some() {
                self.spans
                    .push(Span::new(link.start as usize, link.end as usize).color(c(ACCENT)));
                resolved.push(link);
            } else if link.id.starts_with("[[") {
                self.spans.push(
                    Span::new(link.start as usize, link.end as usize)
                        .color(c(UNRESOLVED_WIKI).alpha(UNRESOLVED_ALPHA)),
                );
            }
        }
        self.links = resolved;
        self.spans.sort_by_key(|span| span.start);
    }

    pub(super) fn render(&self, size: f32, weight: f32, height: f32, color: u32) -> El {
        let mut label = text(self.value.clone())
            .spans(self.spans.clone())
            .color(c(color))
            .font(font(size, weight).lh(height))
            .w_full()
            .wrap_anywhere();
        if self.links.is_empty() {
            return label;
        }
        for link in &self.links {
            label = label.link(link.clone());
        }
        label.on_link(|state: &mut State, id, tx| {
            super::sync_editing(state);
            let Some(model) = state.home.notes_mut() else {
                return;
            };
            if let Some(destination) = model.destination(id) {
                model.visit(destination);
                model.reveal(tx);
            }
        })
    }
}

fn link(input: &str) -> Option<(&str, &str)> {
    if let Some(wiki) = input.strip_prefix("[[") {
        let (target, rest) = wiki.split_once("]]")?;
        return Some((target.rsplit('|').next()?, rest));
    }
    let (label, url) = input.strip_prefix('[')?.split_once(']')?;
    let (_, rest) = url.strip_prefix('(')?.split_once(')')?;
    Some((label, rest))
}

#[derive(Debug)]
pub(super) struct Markup {
    source: String,
    parsed: std::cell::OnceCell<Box<Inline>>,
}

impl Markup {
    fn new(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            parsed: std::cell::OnceCell::new(),
        }
    }

    fn inline(&self, model: &Model) -> &Inline {
        self.parsed.get_or_init(|| {
            let mut inline = Inline::parse(&self.source);
            inline.bind(model);
            Box::new(inline)
        })
    }

    #[cfg(test)]
    pub(super) fn ready(&self) -> bool {
        self.parsed.get().is_some()
    }
}

#[derive(Debug)]
pub(super) enum Block {
    Heading(Markup, u8, usize),
    Text(Markup),
    Image(super::images::Image),
    Quote(Vec<Markup>),
    Code { lang: String, chunks: Vec<String> },
    Table(Vec<Vec<Markup>>),
    Rule,
}

fn cells(value: &str) -> impl Iterator<Item = &str> {
    let value = value.trim();
    let value = value.strip_prefix('|').unwrap_or(value);
    value
        .strip_suffix('|')
        .unwrap_or(value)
        .split('|')
        .map(str::trim)
}

fn divider(value: &str) -> bool {
    value.contains('|')
        && cells(value).all(|part| {
            let dashes = part.trim_matches(':');
            !dashes.is_empty() && dashes.bytes().all(|b| b == b'-')
        })
}

fn flush(blocks: &mut Vec<Block>, paragraph: &mut String) {
    if !paragraph.is_empty() {
        blocks.push(Block::Text(Markup::new(std::mem::take(paragraph))));
    }
}

fn strip_quote(value: &str) -> Option<&str> {
    value
        .strip_prefix("> ")
        .or_else(|| (value == ">").then_some(""))
}

fn parse_quote(
    first: &str,
    source_rows: &mut Vec<usize>,
    lines: &mut std::iter::Peekable<std::iter::Enumerate<std::str::Lines<'_>>>,
) -> Block {
    let mut paragraphs = Vec::new();
    let mut current = String::new();
    let push_line = |line: &str, paragraphs: &mut Vec<Markup>, current: &mut String| {
        if line.is_empty() {
            if !current.is_empty() {
                paragraphs.push(Markup::new(std::mem::take(current)));
            }
        } else {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(line);
        }
    };
    push_line(first, &mut paragraphs, &mut current);
    while let Some((line_no, next)) = lines.next_if(|(_, line)| strip_quote(line.trim()).is_some())
    {
        if let Some(content) = strip_quote(next.trim()) {
            if current.is_empty() && !content.is_empty() && !paragraphs.is_empty() {
                source_rows.push(line_no);
            }
            push_line(content, &mut paragraphs, &mut current);
        }
    }
    if !current.is_empty() {
        paragraphs.push(Markup::new(current));
    }
    Block::Quote(paragraphs)
}

pub(super) fn parse(body: &str, title: &str, headings: &[Heading]) -> (Vec<Block>, Vec<usize>) {
    let mut source_rows = Vec::new();
    let mut blocks = Vec::new();
    let mut lines = body.lines().enumerate().peekable();
    let mut headings = headings.iter().peekable();
    let mut paragraph = String::new();
    while let Some((i, source)) = lines.next() {
        let value = source.trim();
        if value.is_empty() {
            flush(&mut blocks, &mut paragraph);
            continue;
        }
        let row = source_rows.len();
        source_rows.push(i);
        let block = if let Some(mark) = FENCES.iter().find(|mark| value.starts_with(**mark)) {
            let lang = value
                .trim_start_matches(*mark)
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_lowercase();
            let mut chunks = Vec::new();
            for (i, (line_no, line)) in lines
                .by_ref()
                .take_while(|(_, line)| !line.trim_start().starts_with(*mark))
                .enumerate()
            {
                if i % 8 == 0 {
                    if i > 0 {
                        source_rows.push(line_no);
                    }
                    chunks.push(line.to_owned());
                } else if let Some(chunk) = chunks.last_mut() {
                    chunk.push('\n');
                    chunk.push_str(line);
                }
            }
            Block::Code { lang, chunks }
        } else if let Some(heading) = headings.next_if(|h| h.line == i) {
            if heading.level == 1 && heading.text == title {
                source_rows.truncate(row);
                continue;
            }
            Block::Heading(Markup::new(&heading.text), heading.level, i)
        } else if value.contains('|') && lines.next_if(|(_, line)| divider(line)).is_some() {
            let mut rows = vec![cells(value).map(Markup::new).collect()];
            while let Some((line_no, line)) = lines.next_if(|(_, line)| line.contains('|')) {
                source_rows.push(line_no);
                rows.push(cells(line).map(Markup::new).collect());
            }
            Block::Table(rows)
        } else if let Some(image) = super::images::Image::parse(value) {
            Block::Image(image)
        } else if let Some(quote) = strip_quote(value) {
            parse_quote(quote, &mut source_rows, &mut lines)
        } else if let Some(item) = BULLETS.iter().find_map(|prefix| value.strip_prefix(prefix)) {
            Block::Text(Markup::new(format!("•  {item}")))
        } else if matches!(value, "---" | "___" | "***") {
            Block::Rule
        } else if value
            .split_once(". ")
            .is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        {
            Block::Text(Markup::new(value))
        } else {
            if !paragraph.is_empty() {
                source_rows.truncate(row);
                paragraph.push(' ');
            }
            paragraph.push_str(value);
            if source.ends_with("  ") {
                flush(&mut blocks, &mut paragraph);
            }
            continue;
        };
        flush(&mut blocks, &mut paragraph);
        blocks.push(block);
    }
    flush(&mut blocks, &mut paragraph);
    (blocks, source_rows)
}

fn hash_comments(lang: &str) -> bool {
    matches!(
        lang,
        "sh" | "bash" | "zsh" | "shell" | "py" | "python" | "toml" | "yaml" | "yml" | "rb" | "ruby"
    )
}

fn scan_string(code: &str, start: usize, quote: char) -> usize {
    let mut escaped = false;
    let rest = &code[start + quote.len_utf8()..];
    for (offset, ch) in rest.char_indices() {
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == quote || ch == '\n' {
            return start + quote.len_utf8() + offset + ch.len_utf8();
        }
    }
    code.len()
}

fn highlight_code(code: &str, lang: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    let allow_hash = hash_comments(lang);
    let mut index = 0;
    while index < code.len() {
        let rest = &code[index..];
        let Some(ch) = rest.chars().next() else {
            break;
        };
        if rest.starts_with("//") || (allow_hash && ch == '#') {
            let end = rest.find('\n').map_or(code.len(), |n| index + n);
            spans.push(Span::new(index, end).color(c(MUTED)));
            index = end;
            continue;
        }
        if ch == '"' {
            let end = scan_string(code, index, '"');
            spans.push(Span::new(index, end).color(c(CODE_STRING)));
            index = end;
            continue;
        }
        if ch == '\'' {
            let after = &rest[1..];
            let next_is_char_lit = after.starts_with('\\')
                || after.chars().nth(1).is_some_and(|second| second == '\'');
            if next_is_char_lit {
                let end = scan_string(code, index, '\'');
                spans.push(Span::new(index, end).color(c(CODE_STRING)));
                index = end;
                continue;
            }
        }
        if ch.is_ascii_digit() {
            let len = rest
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '.')
                .unwrap_or(rest.len());
            spans.push(Span::new(index, index + len).color(c(CODE_NUMBER)));
            index += len;
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' {
            let len = rest
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            let word = &rest[..len];
            if KEYWORDS.contains(&word) {
                spans.push(Span::new(index, index + len).color(c(CODE_KEYWORD)));
            } else if PRIMITIVE_TYPES.contains(&word)
                || (ch.is_ascii_uppercase() && word.chars().any(char::is_lowercase))
            {
                spans.push(Span::new(index, index + len).color(c(CODE_TYPE)));
            }
            index += len;
            continue;
        }
        index += ch.len_utf8();
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_spans_use_utf8_offsets_and_keep_code_literal() {
        let content = Inline::parse("é **Hello** `**raw**` [docs](guide.md) *");
        assert_eq!(content.value, "é Hello **raw** docs *");
        assert_eq!(content.spans[0].start, 3);
        assert_eq!(content.spans[0].weight, Some(600.));
        assert!(content.spans[1].mono);
        assert_eq!(content.links[0].id, "[docs](guide.md)");
    }

    #[test]
    fn italic_markers_work_without_breaking_snake_case_identifiers() {
        let content = Inline::parse("Use *star* and _under_ with snake_case_name intact");
        assert_eq!(
            content.value,
            "Use star and under with snake_case_name intact"
        );
        let italics: Vec<_> = content
            .spans
            .iter()
            .filter(|s| s.italic)
            .map(|s| &content.value[s.start as usize..s.end as usize])
            .collect();
        assert_eq!(italics, ["star", "under"]);
    }

    #[test]
    fn paragraphs_tables_quotes_headings_and_code_parse_distinctly() {
        let doc = "# Top\n## Second\n### Third\n\nSoft\nbreak\n\n> First line\n> second line\n\n| Key | Detail |\n| :--- | ---: |\n| `id` | **Name** |\n\n```rust\nlet count: usize = 42;\n```";
        let headings = krad_domain::outline(doc);
        let (blocks, _) = parse(doc, "", &headings);
        assert!(matches!(
            blocks.as_slice(),
            [
                Block::Heading(_, 1, _),
                Block::Heading(_, 2, _),
                Block::Heading(_, 3, _),
                Block::Text(p),
                Block::Quote(q),
                Block::Table(rows),
                Block::Code { lang, chunks }
            ] if p.inline(&Model::default()).value == "Soft break"
                && q.len() == 1
                && q[0].inline(&Model::default()).value == "First line second line"
                && rows.len() == 2
                && rows[1][0].inline(&Model::default()).value == "id"
                && lang == "rust"
                && chunks == &["let count: usize = 42;"]
        ));
        let spans = highlight_code("let count: usize = 42; // ok", "rust");
        assert!(spans.iter().any(|s| s.color == Some(c(CODE_KEYWORD))));
        assert!(spans.iter().any(|s| s.color == Some(c(CODE_TYPE))));
        assert!(spans.iter().any(|s| s.color == Some(c(CODE_NUMBER))));
        assert!(spans.iter().any(|s| s.color == Some(c(MUTED))));
    }
}

#[test]
fn only_resolved_internal_links_receive_click_targets_while_unresolved_wikis_stay_tinted() {
    use krad_domain::{Note, VaultIndex};
    let mut model = Model {
        vault: VaultIndex::new([
            ("a.md".into(), Note::parse("# First")),
            ("b.md".into(), Note::parse("# Other")),
        ])
        .into(),
        ..Model::default()
    };
    model.select(0);
    let mut inline =
        Inline::parse("é [[b|Read]] [web](https://example.com) [[missing]] [More](b.md)");
    inline.bind(&model);
    let labels: Vec<_> = inline
        .links
        .iter()
        .map(|link| &inline.value[link.start as usize..link.end as usize])
        .collect();
    assert_eq!(labels, ["Read", "More"]);
    let missing_start = inline.value.find("missing");
    assert!(missing_start.is_some_and(|start| {
        inline.spans.iter().any(|span| {
            span.start as usize == start
                && span.color == Some(c(UNRESOLVED_WIKI).alpha(UNRESOLVED_ALPHA))
        })
    }));
}
