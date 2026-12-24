use super::Model;
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    ui::widgets::{c, label, mono, ACTIVE, MUTED, SUB, WHITE},
    ui::Load,
    State,
};

use krad_repo::TextMatch;
use rune::{col, el, row, El, Key, KeyEvent, Mods, ScrollSpec, TextEdit, Tx};
use std::path::Path;

const INPUT: &str = "editor-search-input";
const LIMIT: usize = 500;
const SCROLL: &str = "editor-find-scroll";
const ROW: f32 = 46.;

pub(super) struct Search {
    query: TextEdit,
    submitted: String,
    hits: Load<Vec<TextMatch>>,
    queued: Option<String>,
    selected: usize,
    opened: Option<usize>,
}

impl Model {
    pub(crate) fn find_in_files(&mut self, tx: &mut Tx) {
        self.search.get_or_insert_with(|| Search {
            query: TextEdit::new(""),
            submitted: String::new(),
            hits: Load::Idle,
            queued: None,
            selected: 0,
            opened: None,
        });
        tx.focus(INPUT, false);
    }

    pub(crate) fn close_search(&mut self) {
        self.search = None;
    }

    pub(super) fn refresh_search(&mut self) {
        if let Some(search) = &mut self.search {
            search.hits = Load::Idle;
            search.queued = None;
            if search.query.text == search.submitted {
                self.submit_search();
            }
        }
    }

    fn submit_search(&mut self) {
        let link = self.link();
        let Some(search) = self.search.as_mut() else {
            return;
        };
        if !krad_domain::is_rooted(&self.root) || search.query.text.is_empty() {
            return;
        }
        if matches!(search.hits, Load::Pending(_)) {
            search.queued =
                (search.query.text != search.submitted).then(|| search.query.text.clone());
            return;
        }
        search.selected = 0;
        search.opened = None;
        let root = self.root.clone();
        let needle = search.query.text.clone();
        search.submitted.clone_from(&needle);
        search.hits.start(move || {
            krad_repo::search_text(&link, &root, &needle, LIMIT + 1)
                .map_err(|error| error.to_string())
        });
    }

    pub(super) fn poll_search(&mut self, tx: &mut Tx) -> bool {
        let Some(search) = self.search.as_mut() else {
            return false;
        };
        if !search.hits.poll(tx) {
            return false;
        }
        if search.queued.take().is_some_and(|q| q == search.query.text) {
            self.submit_search();
        } else {
            tx.scroll_to_instant(SCROLL, 0., 0.);
        }
        true
    }

    pub(super) fn opened_match(&self, line: usize) -> bool {
        let Some(search) = &self.search else {
            return false;
        };
        let Some(hit) = search.opened.and_then(|i| search.results().get(i)) else {
            return false;
        };
        usize::try_from(hit.line) == Ok(line)
            && self
                .selected_path()
                .is_some_and(|p| Some(p) == relative(hit, &self.root))
    }

    fn open_match(&mut self, index: usize, drafts: &crate::features::drafts::Model) {
        let Some(search) = self.search.as_mut() else {
            return;
        };
        let Some(hit) = search.results().get(index) else {
            return;
        };
        if let Some(path) = relative(hit, &self.root) {
            let target = (path.to_owned(), usize::try_from(hit.line).ok());
            search.selected = index;
            search.opened = Some(index);
            self.open_at(target.0, target.1, drafts);
        }
    }
}

impl Search {
    fn step(&mut self, back: bool, tx: &mut Tx) {
        let count = self.results().len().min(LIMIT);
        if count == 0 {
            return;
        }
        self.selected = (self.selected + if back { count - 1 } else { 1 }) % count;
        tx.scroll_center_unless_visible_in_instant(
            SCROLL,
            format!("editor-match-{}", self.selected),
        );
    }

    fn results(&self) -> &[TextMatch] {
        match &self.hits {
            Load::Ready(hits) if self.query.text == self.submitted => hits,
            _ => &[],
        }
    }

    fn status(&self) -> String {
        match &self.hits {
            Load::Pending(_) if self.queued.as_ref() == Some(&self.query.text) => {
                "Searching…".into()
            }
            _ if self.query.text != self.submitted => "Press Enter to search".into(),
            Load::Pending(_) => "Searching…".into(),
            Load::Idle => "Press Enter to search".into(),
            Load::Failed(message) => message.clone(),
            Load::Ready(hits) => match hits.len() {
                0 => "No matches".into(),
                1 => "1 matching line".into(),
                n if n > LIMIT => format!("First {LIMIT} matching lines"),
                n => format!("{n} matching lines"),
            },
        }
    }
}

fn input(search: &Search) -> El {
    super::find::field(&search.query)
        .key(INPUT)
        .label("Find in files")
        .single_line()
        .on_edit_opt(|s: &mut State| Some(&mut s.home.editor.search.as_mut()?.query))
        .on_input_key(|s: &mut State, event: &KeyEvent, tx: &mut Tx| {
            if event.mods != Mods::default() {
                return false;
            }
            let editor = &mut s.home.editor;
            let Some(search) = &mut editor.search else {
                return false;
            };
            match event.key {
                Key::Up | Key::Down => search.step(event.key == Key::Up, tx),
                Key::Enter if !search.results().is_empty() => {
                    let index = search.selected;
                    editor.open_match(index, &s.home.drafts);
                }
                Key::Enter => editor.submit_search(),
                Key::Escape => {
                    editor.close_search();
                    tx.focus("Find in files", true);
                }
                _ => return false,
            }
            true
        })
        .placeholder("Search project text", c(MUTED))
}

fn relative<'a>(hit: &'a TextMatch, root: &Path) -> Option<&'a Path> {
    hit.path.strip_prefix(root).ok()
}

fn excerpt(text: &str, query: &str) -> El {
    let Some(range) = first_match(text, query) else {
        return mono(text, 12., WHITE).w_full().truncate_fade();
    };
    let start = text[..range.start]
        .char_indices()
        .rev()
        .nth(7)
        .map_or(0, |(i, _)| i);
    let prefix = if start == 0 { "" } else { "…" };
    let offset = prefix.len();
    let mark = rune::Span::new(range.start - start + offset, range.end - start + offset)
        .bold()
        .color(c(WHITE));
    mono(&format!("{prefix}{}", &text[start..]), 12., SUB)
        .spans(vec![mark])
        .w_full()
        .truncate_fade()
}

fn first_match(text: &str, query: &str) -> Option<std::ops::Range<usize>> {
    if query.is_empty() {
        return None;
    }
    let needle = query.to_lowercase();
    let start = text.to_lowercase().find(&needle)?;
    let end = start + needle.len();
    let mut offset = 0;
    let mut first = None;
    for (index, ch) in text.char_indices() {
        offset += ch.to_lowercase().map(char::len_utf8).sum::<usize>();
        if offset > start {
            first.get_or_insert(index);
        }
        if offset >= end {
            return Some(first?..index + ch.len_utf8());
        }
    }
    None
}

fn result_row(s: &State, index: usize) -> El {
    let editor = &s.home.editor;
    let Some(search) = &editor.search else {
        return el();
    };
    let Some(hit) = search.results().get(index) else {
        return el();
    };
    let Some(path) = relative(hit, &editor.root) else {
        return el();
    };
    let location = format!("{}:{}", path.display(), hit.line);
    let mut item = col()
        .key(format!("editor-match-{index}"))
        .role("button")
        .label(format!("{location} {}", hit.text.trim()))
        .focusable(true)
        .press_on_return()
        .h(ROW)
        .px(6.)
        .py(4.)
        .gap(2.)
        .radius(6.)
        .hover_fill(c(ACTIVE))
        .child(label(&location, 12., SUB).w_full().truncate())
        .child(excerpt(hit.text.trim(), &search.submitted))
        .on_press(move |s: &mut State| s.home.editor.open_match(index, &s.home.drafts));
    if search.selected == index {
        item = item.fill(c(ACTIVE)).current(rune::Current::Location);
    }
    item
}

pub(super) fn view(search: &Search) -> El {
    let count = search.results().len().min(LIMIT);
    col()
        .key("editor-find")
        .grow(1.)
        .min_h(0.)
        .gap(6.)
        .child(
            row()
                .items_center()
                .h(32.)
                .gap(4.)
                .child(
                    crate::ui::tokens::button("Back to files")
                        .size(28., 28.)
                        .child(crate::ui::tokens::icon(
                            Mark::new(Glyph::ChevronLeft, "M9.5 3.5 5 8l4.5 4.5"),
                            16.,
                            SUB,
                        ))
                        .on_press(|s: &mut State| s.home.editor.close_search()),
                )
                .child(label("Find in files", 13., WHITE).grow(1.)),
        )
        .child(input(search))
        .child(label(&search.status(), 12., MUTED).wrap())
        .child(
            col()
                .key(SCROLL)
                .grow(1.)
                .min_h(0.)
                .scroll(ScrollSpec::default())
                .child(
                    col()
                        .key("editor-find-list")
                        .w_full()
                        .growth(rune::GrowthSpec::default())
                        .virtual_rows_version(count)
                        .virtual_rows(
                            count,
                            ROW,
                            |_: &State, i| format!("editor-match-{i}").into(),
                            result_row,
                        ),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn highlight_uses_original_byte_positions_after_unicode_case_expansion() {
        let line = "İ ✨ ΚαΦΈ ΚαΦΈ";
        let found = first_match(line, "καφέ");
        assert_eq!(found.and_then(|r| line.get(r)), Some("ΚαΦΈ"));
        assert_eq!(first_match(line, "absent"), None);
    }

    #[test]
    fn only_the_last_submitted_query_runs_after_a_slow_search() -> std::io::Result<()> {
        use super::super::tests::{runtime, settle, temp_dir};
        let root = temp_dir("queued-search")?;
        std::fs::write(root.join("file.rs"), "first\nsecond\nthird\n")?;
        let mut rt = runtime(State::default());
        settle(&mut rt, &root)?;
        let (sender, receiver) = std::sync::mpsc::channel();
        rt.update(|s, tx| {
            let editor = &mut s.home.editor;
            editor.find_in_files(tx);
            if let Some(search) = editor.search.as_mut() {
                search.hits = Load::Pending(receiver);
                search.submitted = "first".into();
                search.query.replace_text("second");
            }
            editor.submit_search();
            if let Some(search) = editor.search.as_mut() {
                search.query.replace_text("third");
            }
            editor.submit_search();
        });
        sender
            .send(Ok(vec![]))
            .map_err(|_| std::io::Error::other("dropped active search"))?;
        for _ in 0..200 {
            settle(&mut rt, &root)?;
            if rt.find("editor-match-0").is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let hits = rt
            .state
            .home
            .editor
            .search
            .as_ref()
            .map_or(&[][..], Search::results);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].line, 3);
        std::fs::remove_dir_all(root)
    }
}
