use super::*;
#[test]
fn tokenizer_highlights_rust_palette_and_lifetimes() {
    let source = "const CAPACITY: usize = 256; // limit";
    let spans = tokenize(source, Language::Rust);
    let tokens: Vec<_> = spans
        .iter()
        .map(|span| (&source[span.start as usize..span.end as usize], span.color))
        .collect();
    assert_eq!(
        tokens,
        vec![
            ("const", Some(ink(SYN_KEYWORD))),
            ("CAPACITY", Some(ink(SYN_CONSTANT))),
            ("usize", Some(ink(SYN_TYPE))),
            ("256", Some(ink(SYN_NUMBER))),
            ("// limit", Some(ink(SYN_COMMENT))),
        ]
    );
    let fn_line = "pub fn publish<'a>(&self, e: Event) -> &'a str { \"ok\" }";
    let fn_spans = tokenize(fn_line, Language::Rust);
    let fn_tokens: Vec<_> = fn_spans
        .iter()
        .map(|span| (&fn_line[span.start as usize..span.end as usize], span.color))
        .collect();
    assert!(fn_tokens.contains(&("publish", Some(ink(SYN_FUNCTION)))));
    assert!(fn_tokens.contains(&("'a", Some(ink(SYN_KEYWORD)))));
    assert!(fn_tokens.contains(&("Event", Some(ink(SYN_TYPE)))));
    assert!(fn_tokens.contains(&("\"ok\"", Some(ink(SYN_STRING)))));
}

#[test]
fn tokenizer_covers_other_languages() {
    assert_eq!(detect_language(Path::new("app.tsx")), Language::Script);
    assert_eq!(detect_language(Path::new("run.py")), Language::Python);
    assert_eq!(detect_language(Path::new("data.json")), Language::Json);
    assert_eq!(detect_language(Path::new("Cargo.toml")), Language::Toml);
    assert_eq!(detect_language(Path::new("README.md")), Language::Markdown);
    assert_eq!(detect_language(Path::new("deploy.sh")), Language::Shell);

    let py = "def fetch(url): # note";
    let py_spans = tokenize(py, Language::Python);
    assert_eq!(py_spans[0].color, Some(ink(SYN_KEYWORD)));
    assert_eq!(py_spans[1].color, Some(ink(SYN_FUNCTION)));
    assert_eq!(py_spans[2].color, Some(ink(SYN_COMMENT)));

    let toml = "[package] # meta";
    let toml_spans = tokenize(toml, Language::Toml);
    assert_eq!(toml_spans.len(), 2);
    assert_eq!(toml_spans[0].color, Some(ink(SYN_TYPE)));
    assert_eq!(toml_spans[1].color, Some(ink(SYN_COMMENT)));

    let md = "Use `cargo test` in [docs](https://example.com)";
    let md_spans = tokenize(md, Language::Markdown);
    assert_eq!(md_spans.len(), 2);
    assert_eq!(md_spans[0].color, Some(ink(SYN_FUNCTION)));
    assert_eq!(md_spans[1].color, Some(ink(SYN_STRING)));
}
