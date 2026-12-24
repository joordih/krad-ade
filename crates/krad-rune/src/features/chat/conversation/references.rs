use super::mentioned::spaced_path;
use crate::{
    features::{chat::viewer, editor::mention::Target},
    ui::markdown::{self, Inline},
    Page, State,
};
use rune::{El, Icon, InlineIcon, Tx};
use std::ops::Range;
use std::path::{Component, Path};

const EXTENSIONS: &[&str] = &[
    "rs", "toml", "lock", "md", "js", "jsx", "ts", "tsx", "json", "yaml", "yml", "html", "css",
    "scss", "swift", "py", "java", "c", "h", "cpp", "go", "sh", "xml", "sql", "txt", "png", "jpg",
    "jpeg", "gif", "webp", "svg", "vue", "rb", "kt", "dart", "zig", "lua", "php", "csv", "pdf",
    "mjs", "cjs", "mdx", "env", "conf", "ini", "gradle", "cs", "cxx", "hpp", "hxx", "svelte", "ex",
    "exs", "r", "scala", "kts", "ipynb",
];

static FILE: Icon = Icon {
    name: "chat-file",
    view: 16.,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round" d="M3 1.5h6l4 4v9H3zM9 2v4h4M5 9h6M5 11.5h4"/>"#,
};
static FOLDER: Icon = Icon {
    name: "chat-folder",
    view: 16.,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round" d="M1 3h5l2 2h7v8H1z"/>"#,
};

fn location(value: &str) -> (&str, Option<usize>) {
    let mut parts = value.split([':', '#']);
    let path = parts.next().unwrap_or_default();
    let line = parts
        .next()
        .and_then(|v| v.trim_start_matches('L').parse().ok())
        .filter(|n| *n > 0);
    (path, line)
}

pub(super) fn reference(token: &str) -> Option<&str> {
    let token = token.split_once("](").map_or(token, |(_, target)| target);
    let value = token
        .trim_matches(['(', ')', '[', ']', '"', '\'', '`', ',', ';', '!', '?'])
        .trim_end_matches(['.', ',', ')', ']', ':']);
    let value = value.strip_prefix('@').unwrap_or(value);
    if value.contains(['@', '\\', '*', '=', '?']) || value.contains("//") || value.len() > 1024 {
        return None;
    }
    let (path, line) = location(value);
    if value.contains([':', '#']) && line.is_none() {
        return None;
    }
    let p = Path::new(path);
    if !p.components().all(|c| {
        matches!(
            c,
            Component::RootDir | Component::Normal(_) | Component::CurDir
        )
    }) {
        return None;
    }
    let name = p.file_name()?.to_str()?;
    let file = p
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| EXTENSIONS.contains(&ext));
    (file
        || matches!(name, "Dockerfile" | "Makefile" | "justfile" | "LICENSE")
        || path.ends_with('/')
        || path.starts_with("./")
        || path.starts_with('/')
        || path.split('/').count() > 2)
        .then_some(value)
}

fn folder(path: &str) -> bool {
    path.ends_with('/')
        || (Path::new(path).extension().is_none()
            && !matches!(
                path.rsplit('/').next(),
                Some("Dockerfile" | "Makefile" | "justfile" | "LICENSE")
            ))
}

fn open(s: &mut State, id: &str, tx: &mut Tx) {
    let Some(root) = s
        .home
        .group()
        .map(|group| group.root.clone())
        .filter(|root| krad_domain::is_rooted(root))
    else {
        return;
    };
    let (path, line) = location(id);
    let absolute = Path::new(path);
    let relative = if krad_domain::is_rooted(absolute) {
        let Ok(inner) = absolute.strip_prefix(&root) else {
            return;
        };
        inner
    } else {
        absolute.strip_prefix(".").unwrap_or(absolute)
    };
    if relative.as_os_str().is_empty()
        || !relative
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
    {
        return;
    }
    s.home.navigate(Page::Editor);
    let target = if folder(path) {
        Target::Folder
    } else {
        Target::File { line }
    };
    s.home
        .editor
        .open_mention(&root, relative.to_owned(), target);
    tx.request_poll();
}

fn glyph(value: &str) -> InlineIcon {
    let shape = if folder(location(value).0) {
        crate::ui::glyphs::Glyph::Folder.or(&FOLDER)
    } else {
        crate::ui::glyphs::Glyph::File.or(&FILE)
    };
    InlineIcon::glyph(shape)
        .size(14.)
        .gap(4.)
        .color(markdown::link_ink())
}

fn follow(s: &mut State, target: &str, tx: &mut Tx) {
    if markdown::is_url(target) {
        markdown::open_url(s, target, tx);
    } else if let Some(photo) = s.home.chat.picture(target) {
        let opener = tx.focused().map(str::to_owned);
        viewer::open(s, [photo].into(), 0, opener, tx);
    } else {
        open(s, target, tx);
    }
}

fn spaced_paths(inline: &Inline) -> Vec<(Range<usize>, String)> {
    inline
        .spans
        .iter()
        .filter(|span| span.mono)
        .map(|span| span.start as usize..span.end as usize)
        .filter_map(|range| {
            let code = inline.text.get(range.clone())?;
            spaced_path(code).then(|| (range, code.to_owned()))
        })
        .collect()
}

fn link_references(mut el: El, text: &str, taken: &[(Range<usize>, String)]) -> (El, bool) {
    let mut linked = false;
    for token in text.split_whitespace() {
        let Some(value) = reference(token) else {
            continue;
        };
        let at = value.as_ptr() as usize - text.as_ptr() as usize;
        let range = at..at + value.len();
        if taken
            .iter()
            .any(|(link, _)| link.start < range.end && range.start < link.end)
        {
            continue;
        }
        el = el
            .inline_icon(at, glyph(value))
            .link(markdown::link(range, value));
        linked = true;
    }
    (el, linked)
}

pub(super) fn decorate(el: El, text: &str, taken: &[(Range<usize>, String)]) -> El {
    let (el, linked) = link_references(el, text, taken);
    if linked {
        el.on_link(follow)
    } else {
        el
    }
}

pub(super) fn decorate_inline(el: El, inline: &Inline) -> El {
    let mut taken = spaced_paths(inline);
    let paths = taken.len();
    taken.extend_from_slice(&inline.links);
    let (mut el, mut linked) = link_references(el, &inline.text, &taken);
    for (range, target) in &taken[..paths] {
        el = el
            .inline_icon(range.start, glyph(target))
            .link(markdown::link(range.clone(), target));
        linked = true;
    }
    for (range, target) in &inline.links {
        let file = reference(target);
        if file.is_none() && !markdown::is_url(target) {
            continue;
        }
        if let Some(file) = file {
            el = el.inline_icon(range.start, glyph(file));
        }
        el = el.link(markdown::link(range.clone(), file.unwrap_or(target)));
        linked = true;
    }
    if linked {
        el.on_link(follow)
    } else {
        el
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chat_paths_are_not_urls_or_parent_traversals() {
        assert_eq!(reference("(src/κ.rs:45),"), Some("src/κ.rs:45"));
        assert_eq!(location("main.py:20:3"), ("main.py", Some(20)));
        assert_eq!(reference("@src/main.rs"), Some("src/main.rs"));
        assert_eq!(reference("src/"), Some("src/"));
        assert_eq!(reference("[source](lib.rs#L42)"), Some("lib.rs#L42"));
        assert_eq!(location("lib.rs#L42"), ("lib.rs", Some(42)));
        for value in [
            "../other.env",
            "a/../secret.rs",
            "https://example.com/a.ts",
            "3.14",
            "and/or",
            "1/2",
        ] {
            assert_eq!(reference(value), None);
        }
    }
}
