mod keywords;
#[cfg(test)]
mod tests;

use crate::ui::theme::syntax as ink;
use keywords::{is_keyword, is_primitive_type};
use rune::Span;
use std::path::Path;

const SYN_KEYWORD: u32 = 0x00f7_99c6;
const SYN_TYPE: u32 = 0x009e_99f7;
const SYN_FUNCTION: u32 = 0x00c3_d4fd;
const SYN_CONSTANT: u32 = 0x00ff_c1a4;
const SYN_NUMBER: u32 = 0x00a2_bcff;
const SYN_STRING: u32 = 0x006b_d586;
const SYN_COMMENT: u32 = 0x0080_8080;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Language {
    Rust,
    Script,
    Python,
    Json,
    Toml,
    Markdown,
    Shell,
    Plain,
}

pub(crate) fn detect_language(path: &Path) -> Language {
    let Some(ext) = path.extension().and_then(|value| value.to_str()) else {
        return Language::Plain;
    };
    if ext.eq_ignore_ascii_case("rs") {
        Language::Rust
    } else if matches!(
        ext.to_ascii_lowercase().as_str(),
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts"
    ) {
        Language::Script
    } else if ext.eq_ignore_ascii_case("py") || ext.eq_ignore_ascii_case("pyi") {
        Language::Python
    } else if ext.eq_ignore_ascii_case("json") || ext.eq_ignore_ascii_case("jsonc") {
        Language::Json
    } else if ext.eq_ignore_ascii_case("toml") {
        Language::Toml
    } else if matches!(ext.to_ascii_lowercase().as_str(), "md" | "markdown" | "mdx") {
        Language::Markdown
    } else if matches!(
        ext.to_ascii_lowercase().as_str(),
        "sh" | "bash" | "zsh" | "fish"
    ) {
        Language::Shell
    } else {
        Language::Plain
    }
}

fn fence_language(name: &str) -> Language {
    let extension = match name {
        "rust" => "rs",
        "typescript" | "javascript" | "java" | "c" | "h" | "cpp" | "c++" | "cs" | "csharp"
        | "go" | "swift" | "kotlin" | "kt" | "php" | "dart" | "scala" => "ts",
        "python" | "ruby" | "rb" => "py",
        "json5" | "jsonl" => "json",
        "ini" | "yaml" | "yml" => "toml",
        "shell" | "console" | "shellsession" | "dockerfile" | "makefile" | "powershell" => "sh",
        name => name,
    };
    detect_language(&Path::new("fence").with_extension(extension))
}

pub(crate) fn highlight(language: &str, code: &str) -> Vec<Span> {
    let language = fence_language(language);
    if language == Language::Plain {
        return Vec::new();
    }
    let mut start = 0;
    let mut spans = Vec::new();
    for line in code.split_inclusive('\n') {
        for span in tokenize(line.trim_end_matches('\n'), language) {
            let moved = Span::new(start + span.start as usize, start + span.end as usize);
            spans.push(Span {
                start: moved.start,
                end: moved.end,
                ..span
            });
        }
        start += line.len();
    }
    spans
}

fn is_screaming_snake(ident: &str) -> bool {
    ident.len() >= 2
        && ident
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
        && ident.bytes().any(|byte| byte.is_ascii_uppercase())
}

fn is_pascal_case(ident: &str) -> bool {
    ident.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
        && (ident.len() == 1 || ident.bytes().any(|byte| byte.is_ascii_lowercase()))
}

fn is_ident_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_ident_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn scan_quoted(bytes: &[u8], start: usize, quote: u8) -> usize {
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == quote {
            return i + 1;
        }
        i += 1;
    }
    bytes.len()
}

fn scan_rust_char(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    if bytes.get(start + 1) == Some(&b'\\') {
        let limit = (start + 12).min(bytes.len());
        let mut i = start + 3;
        while i < limit {
            if bytes[i] == b'\'' {
                return Some(i + 1);
            }
            i += 1;
        }
        return None;
    }
    let ch = text.get(start + 1..)?.chars().next()?;
    let close = start + 1 + ch.len_utf8();
    (ch != '\'' && bytes.get(close) == Some(&b'\'')).then_some(close + 1)
}

fn scan_number(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    if bytes[start] == b'0'
        && matches!(
            bytes.get(start + 1),
            Some(b'x' | b'X' | b'b' | b'B' | b'o' | b'O')
        )
    {
        i = start + 2;
        while i < bytes.len() && (bytes[i].is_ascii_hexdigit() || bytes[i] == b'_') {
            i += 1;
        }
    } else {
        while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
            i += 1;
        }
        if bytes.get(i) == Some(&b'.') && bytes.get(i + 1).is_some_and(u8::is_ascii_digit) {
            i += 2;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                i += 1;
            }
        }
        if matches!(bytes.get(i), Some(b'e' | b'E')) {
            let mut exp = i + 1;
            if matches!(bytes.get(exp), Some(b'+' | b'-')) {
                exp += 1;
            }
            if bytes.get(exp).is_some_and(u8::is_ascii_digit) {
                i = exp + 1;
                while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                    i += 1;
                }
            }
        }
    }
    if bytes.get(i).is_some_and(u8::is_ascii_alphabetic) {
        while i < bytes.len() && is_ident_continue(bytes[i]) {
            i += 1;
        }
    }
    i
}

fn scan_block_comment(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 2;
    while i + 1 < bytes.len() {
        if bytes[i] == b'*' && bytes[i + 1] == b'/' {
            return i + 2;
        }
        i += 1;
    }
    bytes.len()
}

fn tokenize_markdown(text: &str) -> Vec<Span> {
    let trimmed = text.trim_start();
    if trimmed.starts_with('#') {
        let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
        if trimmed.len() == hashes || trimmed.as_bytes().get(hashes) == Some(&b' ') {
            return vec![Span::new(0, text.len()).color(ink(SYN_KEYWORD))];
        }
    }
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] >= 128 {
            i += text[i..].chars().next().map_or(1, char::len_utf8);
            continue;
        }
        if bytes[i..].starts_with(b"<!--") {
            let end = text[i + 4..]
                .find("-->")
                .map_or(bytes.len(), |offset| i + 4 + offset + 3);
            spans.push(Span::new(i, end).color(ink(SYN_COMMENT)));
            i = end;
        } else if bytes[i] == b'`' {
            let end = scan_quoted(bytes, i, b'`');
            spans.push(Span::new(i, end).color(ink(SYN_FUNCTION)));
            i = end;
        } else if bytes[i] == b']' && bytes.get(i + 1) == Some(&b'(') {
            if let Some(close) = text[i + 2..].find(')') {
                let start = i + 2;
                let end = start + close;
                if start < end {
                    spans.push(Span::new(start, end).color(ink(SYN_STRING)));
                }
                i = end + 1;
                continue;
            }
            i += 1;
        } else {
            i += 1;
        }
    }
    spans
}

fn follows_call_open(bytes: &[u8], end: usize, language: Language) -> bool {
    if bytes.get(end) == Some(&b'(') {
        return true;
    }
    if language == Language::Rust
        && bytes.get(end) == Some(&b'!')
        && bytes.get(end + 1) == Some(&b'(')
    {
        return true;
    }
    if matches!(language, Language::Rust | Language::Script) && bytes.get(end) == Some(&b'<') {
        let mut depth = 0_usize;
        for (offset, &byte) in bytes[end..].iter().enumerate() {
            match byte {
                b'<' => depth += 1,
                b'>' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return bytes.get(end + offset + 1) == Some(&b'(');
                    }
                }
                b';' | b'{' | b'}' => return false,
                _ => {}
            }
        }
    }
    false
}

fn classify_ident(text: &str, start: usize, end: usize, language: Language) -> Option<u32> {
    let ident = &text[start..end];
    if is_keyword(language, ident) {
        return Some(SYN_KEYWORD);
    }
    if is_primitive_type(language, ident) {
        return Some(SYN_TYPE);
    }
    if is_screaming_snake(ident) {
        return Some(SYN_CONSTANT);
    }
    if is_pascal_case(ident) {
        return Some(SYN_TYPE);
    }
    follows_call_open(text.as_bytes(), end, language).then_some(SYN_FUNCTION)
}

pub(crate) fn tokenize(text: &str, language: Language) -> Vec<Span> {
    if text.is_empty() || language == Language::Plain {
        return Vec::new();
    }
    if language == Language::Markdown {
        return tokenize_markdown(text);
    }
    let bytes = text.as_bytes();
    let slash_comments = matches!(language, Language::Rust | Language::Script | Language::Json);
    let hash_comments = matches!(
        language,
        Language::Python | Language::Toml | Language::Shell
    );
    let mut spans = Vec::new();
    if language == Language::Toml {
        let trimmed = text.trim_start();
        if trimmed.starts_with('[') {
            if let Some(close) = trimmed.rfind(']') {
                let lead = text.len() - trimmed.len();
                spans.push(Span::new(lead, lead + close + 1).color(ink(SYN_TYPE)));
                let after = lead + close + 1;
                if let Some(comment) = text[after..].find('#') {
                    spans.push(Span::new(after + comment, text.len()).color(ink(SYN_COMMENT)));
                }
                return spans;
            }
        }
    }
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte >= 128 {
            i += text[i..].chars().next().map_or(1, char::len_utf8);
            continue;
        }
        if slash_comments && byte == b'/' && bytes.get(i + 1) == Some(&b'/') {
            spans.push(Span::new(i, bytes.len()).color(ink(SYN_COMMENT)));
            break;
        }
        if slash_comments && byte == b'/' && bytes.get(i + 1) == Some(&b'*') {
            let end = scan_block_comment(bytes, i);
            spans.push(Span::new(i, end).color(ink(SYN_COMMENT)));
            i = end;
            continue;
        }
        if hash_comments && byte == b'#' {
            spans.push(Span::new(i, bytes.len()).color(ink(SYN_COMMENT)));
            break;
        }
        if byte == b'"'
            || (byte == b'`' && matches!(language, Language::Script | Language::Shell))
            || (byte == b'\''
                && matches!(
                    language,
                    Language::Script | Language::Python | Language::Toml | Language::Shell
                ))
        {
            let end = scan_quoted(bytes, i, byte);
            spans.push(Span::new(i, end).color(ink(SYN_STRING)));
            i = end;
            continue;
        }
        if byte == b'\'' && language == Language::Rust {
            if let Some(end) = scan_rust_char(text, i) {
                spans.push(Span::new(i, end).color(ink(SYN_STRING)));
                i = end;
                continue;
            }
            if bytes.get(i + 1).copied().is_some_and(is_ident_start) {
                let mut end = i + 2;
                while end < bytes.len() && is_ident_continue(bytes[end]) {
                    end += 1;
                }
                spans.push(Span::new(i, end).color(ink(SYN_KEYWORD)));
                i = end;
                continue;
            }
        }
        if byte.is_ascii_digit() {
            let end = scan_number(bytes, i);
            spans.push(Span::new(i, end).color(ink(SYN_NUMBER)));
            i = end;
            continue;
        }
        if is_ident_start(byte) {
            let mut end = i + 1;
            while end < bytes.len() && is_ident_continue(bytes[end]) {
                end += 1;
            }
            if let Some(color) = classify_ident(text, i, end, language) {
                spans.push(Span::new(i, end).color(ink(color)));
            }
            i = end;
            continue;
        }
        i += 1;
    }
    spans
}
