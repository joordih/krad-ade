use std::path::Path;

use super::highlight::{CONSTANT, FUNCTION, NUMBER, STRING, TYPE};

const MAX_EXTENSION_LEN: usize = 5;
const JS_BADGE: u32 = 0xf2_cf_76;

const RUST_KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
    "where", "while",
];
const SCRIPT_KEYWORDS: &[&str] = &[
    "as",
    "async",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "default",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "from",
    "function",
    "if",
    "implements",
    "import",
    "in",
    "interface",
    "let",
    "new",
    "null",
    "of",
    "return",
    "static",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "type",
    "typeof",
    "undefined",
    "var",
    "void",
    "while",
];
const PYTHON_KEYWORDS: &[&str] = &[
    "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "elif", "else",
    "except", "False", "finally", "for", "from", "if", "import", "in", "is", "lambda", "None",
    "not", "or", "pass", "raise", "return", "True", "try", "while", "with", "yield",
];
const SHELL_KEYWORDS: &[&str] = &[
    "case", "do", "done", "elif", "else", "esac", "export", "fi", "for", "function", "if", "in",
    "local", "return", "then", "until", "while",
];
const DATA_KEYWORDS: &[&str] = &["true", "false", "null"];
const GENERIC_KEYWORDS: &[&str] = &[
    "if", "else", "for", "while", "return", "const", "let", "var", "fn", "func", "function",
    "struct", "class", "enum", "import", "export", "pub", "true", "false", "null",
];

const RUST_PRIMITIVES: &[&str] = &[
    "bool", "char", "f32", "f64", "i8", "i16", "i32", "i64", "i128", "isize", "str", "u8", "u16",
    "u32", "u64", "u128", "usize", "Self",
];
const SCRIPT_PRIMITIVES: &[&str] = &[
    "any", "bigint", "boolean", "never", "number", "object", "string", "unknown",
];
const PYTHON_PRIMITIVES: &[&str] = &[
    "bool", "bytes", "dict", "float", "int", "list", "set", "str", "tuple",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Language {
    Rust,
    Script,
    Python,
    Toml,
    Json,
    Markdown,
    Shell,
    Generic,
}

impl Language {
    pub(super) fn from_path(path: &Path) -> Self {
        match path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("rs") => Self::Rust,
            Some("ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs") => Self::Script,
            Some("py") => Self::Python,
            Some("toml") => Self::Toml,
            Some("json" | "jsonc") => Self::Json,
            Some("md" | "mdx") => Self::Markdown,
            Some("sh" | "bash" | "zsh" | "fish") => Self::Shell,
            _ => Self::Generic,
        }
    }

    pub(super) fn uses_hash_comment(self) -> bool {
        matches!(self, Self::Python | Self::Toml | Self::Shell)
    }

    pub(super) fn uses_slash_comment(self) -> bool {
        matches!(self, Self::Rust | Self::Script | Self::Json | Self::Generic)
    }

    pub(super) fn is_keyword(self, word: &str) -> bool {
        let list = match self {
            Self::Rust => RUST_KEYWORDS,
            Self::Script => SCRIPT_KEYWORDS,
            Self::Python => PYTHON_KEYWORDS,
            Self::Shell => SHELL_KEYWORDS,
            Self::Toml | Self::Json => DATA_KEYWORDS,
            Self::Markdown => return false,
            Self::Generic => GENERIC_KEYWORDS,
        };
        list.contains(&word)
    }

    pub(super) fn is_primitive_type(self, word: &str) -> bool {
        let list = match self {
            Self::Rust => RUST_PRIMITIVES,
            Self::Script => SCRIPT_PRIMITIVES,
            Self::Python => PYTHON_PRIMITIVES,
            _ => return false,
        };
        list.contains(&word)
    }
}

pub(super) fn badge(path: &Path) -> Option<(String, u32)> {
    let ext = path
        .extension()
        .and_then(|value| value.to_str())
        .filter(|value| !value.is_empty() && value.len() <= MAX_EXTENSION_LEN)?;
    let lower = ext.to_ascii_lowercase();
    let color = match lower.as_str() {
        "ts" | "tsx" => NUMBER,
        "js" | "jsx" | "mjs" | "cjs" => JS_BADGE,
        "md" | "mdx" => FUNCTION,
        "toml" | "json" | "yaml" | "yml" => TYPE,
        "sh" | "bash" | "zsh" | "py" => STRING,
        _ => CONSTANT,
    };
    Some((lower, color))
}
