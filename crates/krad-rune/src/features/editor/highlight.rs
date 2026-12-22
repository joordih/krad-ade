use super::languages::Language;
use crate::ui::widgets::{FAINT, GREEN, MUTED};
use std::path::Path;

pub(super) const KEYWORD: u32 = 0xf7_99_c6;
pub(super) const TYPE: u32 = 0x9e_99_f7;
pub(super) const FUNCTION: u32 = 0xc3_d4_fd;
pub(super) const STRING: u32 = GREEN;
pub(super) const NUMBER: u32 = 0xa2_bc_ff;
pub(super) const CONSTANT: u32 = 0xff_c1_a4;
pub(super) const COMMENT: u32 = MUTED;

const MAX_COLUMNS: usize = 80;
const MIN_BAR_PERCENT: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SourceLine {
    pub(super) text: String,
    pub(super) spans: Vec<(usize, usize, u32)>,
    pub(super) bar_ratio: u8,
    pub(super) bar_color: u32,
}

fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_ident_continue(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn is_all_caps(word: &str) -> bool {
    word.len() >= 2
        && word.starts_with(|ch: char| ch.is_ascii_uppercase())
        && word
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
}

fn is_pascal_case(word: &str) -> bool {
    word.starts_with(|ch: char| ch.is_ascii_uppercase())
        && word.bytes().any(|byte| byte.is_ascii_lowercase())
}

fn scan_string(line: &str, start: usize, quote: char) -> usize {
    let mut chars = line[start + quote.len_utf8()..].char_indices();
    while let Some((off, ch)) = chars.next() {
        if ch == '\\' {
            let _ = chars.next();
            continue;
        }
        if ch == quote {
            return start + quote.len_utf8() + off + ch.len_utf8();
        }
    }
    line.len()
}

fn scan_number(line: &str, start: usize) -> usize {
    let bytes = line.as_bytes();
    let mut i = start;
    if i + 1 < bytes.len() && bytes[i] == b'0' && matches!(bytes[i + 1], b'x' | b'X' | b'b' | b'o')
    {
        i += 2;
    }
    while i < bytes.len()
        && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
    {
        if bytes[i] == b'.' && i + 1 < bytes.len() && bytes[i + 1] == b'.' {
            break;
        }
        i += 1;
    }
    i
}

fn scan_ident(line: &str, start: usize) -> usize {
    let mut end = start;
    for (off, ch) in line[start..].char_indices() {
        if is_ident_continue(ch) {
            end = start + off + ch.len_utf8();
        } else {
            break;
        }
    }
    end
}

fn scan_single_quote(line: &str, start: usize, language: Language) -> (usize, u32) {
    if language == Language::Rust {
        let rest = &line[start + 1..];
        if let Some(first) = rest.chars().next() {
            let is_char_lit = rest
                .get(first.len_utf8()..)
                .is_some_and(|after| after.starts_with('\''));
            if is_ident_start(first) && !is_char_lit {
                return (scan_ident(line, start + 1), CONSTANT);
            }
        }
    }
    (scan_string(line, start, '\''), STRING)
}

fn classify_ident(
    word: &str,
    trailing: &str,
    language: Language,
    after_fn: &mut bool,
) -> Option<u32> {
    if language.is_keyword(word) {
        *after_fn = matches!(word, "fn" | "def" | "function");
        return Some(KEYWORD);
    }
    if *after_fn {
        *after_fn = false;
        return Some(FUNCTION);
    }
    if language.is_primitive_type(word) || is_pascal_case(word) {
        return Some(TYPE);
    }
    if is_all_caps(word) {
        return Some(CONSTANT);
    }
    if trailing.starts_with('(') || trailing.starts_with('!') {
        return Some(FUNCTION);
    }
    if language == Language::Toml && trailing.starts_with('=') {
        return Some(CONSTANT);
    }
    None
}

fn highlight_markdown(line: &str) -> Vec<(usize, usize, u32)> {
    let trimmed = line.trim_start();
    let offset = line.len().saturating_sub(trimmed.len());
    if trimmed.starts_with('#') {
        return vec![(offset, line.len(), KEYWORD)];
    }
    if trimmed.starts_with("```") {
        return vec![(offset, line.len(), COMMENT)];
    }
    let mut spans = Vec::new();
    let mut i = 0;
    while let Some(ch) = line[i..].chars().next() {
        if ch == '`' {
            let end = scan_string(line, i, '`');
            spans.push((i, end, STRING));
            i = end;
            continue;
        }
        i += ch.len_utf8();
    }
    spans
}

fn scan_code_tokens(
    line: &str,
    start_at: usize,
    language: Language,
    in_block: &mut bool,
    spans: &mut Vec<(usize, usize, u32)>,
) {
    let mut i = start_at;
    let mut after_fn = false;
    while let Some(ch) = line[i..].chars().next() {
        if ch.is_ascii_whitespace() {
            i += ch.len_utf8();
            continue;
        }
        let rest = &line[i..];
        if language.uses_slash_comment() && rest.starts_with("//") {
            spans.push((i, line.len(), COMMENT));
            break;
        }
        if language.uses_slash_comment() && rest.starts_with("/*") {
            if let Some(rel) = rest[2..].find("*/") {
                let end = i + 2 + rel + 2;
                spans.push((i, end, COMMENT));
                i = end;
                continue;
            }
            *in_block = true;
            spans.push((i, line.len(), COMMENT));
            break;
        }
        if language.uses_hash_comment() && ch == '#' {
            spans.push((i, line.len(), COMMENT));
            break;
        }
        if ch == '"' || (ch == '`' && language == Language::Script) {
            let end = scan_string(line, i, ch);
            let is_key = language == Language::Json && line[end..].trim_start().starts_with(':');
            spans.push((i, end, if is_key { FUNCTION } else { STRING }));
            i = end;
            after_fn = false;
            continue;
        }
        if ch == '\'' {
            let (end, tone) = scan_single_quote(line, i, language);
            spans.push((i, end, tone));
            i = end;
            after_fn = false;
            continue;
        }
        if ch.is_ascii_digit() {
            let end = scan_number(line, i);
            spans.push((i, end, NUMBER));
            i = end;
            after_fn = false;
            continue;
        }
        if is_ident_start(ch) {
            let end = scan_ident(line, i);
            let trailing = line[end..].trim_start();
            if let Some(tone) = classify_ident(&line[i..end], trailing, language, &mut after_fn) {
                spans.push((i, end, tone));
            }
            i = end;
            continue;
        }
        i += ch.len_utf8();
        after_fn = false;
    }
}

fn highlight_code(line: &str, language: Language, in_block: &mut bool) -> Vec<(usize, usize, u32)> {
    if language == Language::Markdown {
        return highlight_markdown(line);
    }
    let mut spans = Vec::new();
    let mut start_at = 0;
    if *in_block {
        let Some(end) = line.find("*/") else {
            if !line.is_empty() {
                spans.push((0, line.len(), COMMENT));
            }
            return spans;
        };
        spans.push((0, end + 2, COMMENT));
        start_at = end + 2;
        *in_block = false;
    }
    if language == Language::Toml && start_at == 0 {
        let trimmed = line.trim_start();
        let offset = line.len().saturating_sub(trimmed.len());
        if trimmed.starts_with('[') {
            if let Some(close) = trimmed.find(']') {
                spans.push((offset, offset + close + 1, TYPE));
                return spans;
            }
        }
    }
    scan_code_tokens(line, start_at, language, in_block, &mut spans);
    spans
}

fn bar_metrics(line: &str, spans: &[(usize, usize, u32)]) -> (u8, u32) {
    let count = line.trim().chars().count();
    if count == 0 {
        return (0, FAINT);
    }
    let percent = ((count.min(MAX_COLUMNS) * 100) / MAX_COLUMNS).max(MIN_BAR_PERCENT);
    let ratio = u8::try_from(percent).unwrap_or(100);
    let color = spans.first().map_or(
        FAINT,
        |&(_, _, tone)| {
            if tone == COMMENT {
                FAINT
            } else {
                tone
            }
        },
    );
    (ratio, color)
}

pub(super) fn highlight_lines(path: &Path, text: &str) -> Vec<SourceLine> {
    let language = Language::from_path(path);
    let mut in_block = false;
    text.lines()
        .map(|raw| {
            let expanded = raw.replace('\t', "    ");
            let spans = highlight_code(&expanded, language, &mut in_block);
            let (bar_ratio, bar_color) = bar_metrics(&expanded, &spans);
            SourceLine {
                text: expanded,
                spans,
                bar_ratio,
                bar_color,
            }
        })
        .collect()
}
