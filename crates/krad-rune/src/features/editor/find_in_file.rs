use super::{code, Model};
use crate::{
    features::drafts,
    ui::widgets::{c, label, ACTIVE, MARK, SUB, WHITE},
    ui::Load,
    State,
};
use rune::{row, text_input, El, Key, KeyEvent, TextEdit, TextStyle, Tx};
use std::ops::Range;

const INPUT: &str = "file-find-query";
const OPEN: &str = "Find in file";

pub(super) struct Find {
    query: TextEdit,
    submitted: String,
    current: Option<Hit>,
    refocus: Option<(String, std::time::Instant)>,
    count: usize,
    version: Option<Version>,
    anchors: Vec<Hit>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Version {
    Preview,
    Draft { model: u64, revision: u64 },
}

impl Version {
    fn draft(edit: &TextEdit) -> Self {
        Self::Draft {
            model: edit.model_id(),
            revision: edit.content_revision(),
        }
    }
}

const MATCH_STRIDE: usize = 64;
const LINE_STRIDE: usize = 64;
const BYTE_STRIDE: usize = 4096;

#[derive(Clone)]
struct Hit {
    line: usize,
    bytes: Range<usize>,
    ordinal: usize,
}

impl Find {
    fn new(text: &str) -> Self {
        Self {
            query: TextEdit::new(text),
            submitted: String::new(),
            current: None,
            refocus: None,
            count: 0,
            version: None,
            anchors: Vec::new(),
        }
    }

    fn rebuild<'a>(&mut self, line_at: impl Fn(usize) -> Option<&'a str>, version: Version) {
        self.current = None;
        self.count = 0;
        self.anchors.clear();
        self.submitted.clone_from(&self.query.text);
        self.version = Some(version);
        if self.submitted.is_empty() {
            return;
        }
        let mut offset = 0;
        let mut last = 0;
        for (line, text) in (0..).map_while(line_at).enumerate() {
            for (byte, found) in text.match_indices(&self.submitted) {
                self.count += 1;
                if self.anchors.last().is_none_or(|a| {
                    self.count - a.ordinal >= MATCH_STRIDE
                        || line - a.line >= LINE_STRIDE
                        || offset + byte - last >= BYTE_STRIDE
                }) {
                    self.anchors.push(Hit {
                        line,
                        bytes: byte..byte + found.len(),
                        ordinal: self.count,
                    });
                    last = offset + byte;
                }
            }
            offset += text.len();
        }
    }

    fn lookup<'a>(
        &self,
        ordinal: usize,
        line_at: impl Fn(usize) -> Option<&'a str>,
    ) -> Option<Hit> {
        let n = self.anchors.partition_point(|a| a.ordinal <= ordinal);
        let anchor = self.anchors.get(n.checked_sub(1)?)?;
        if ordinal == anchor.ordinal {
            return Some(anchor.clone());
        }
        let mut remaining = ordinal - anchor.ordinal;
        for (line, text) in (anchor.line..).map_while(|i| Some((i, line_at(i)?))) {
            let start = if line == anchor.line {
                anchor.bytes.end
            } else {
                0
            };
            for (byte, found) in text.get(start..)?.match_indices(&self.submitted) {
                remaining -= 1;
                if remaining == 0 {
                    let byte = start + byte;
                    return Some(Hit {
                        line,
                        bytes: byte..byte + found.len(),
                        ordinal,
                    });
                }
            }
        }
        None
    }

    fn advance<'a>(
        &mut self,
        line_at: impl Fn(usize) -> Option<&'a str>,
        version: Version,
        backwards: bool,
    ) {
        if self.version != Some(version) || self.submitted != self.query.text {
            self.rebuild(&line_at, version);
        }
        if self.count == 0 {
            return;
        }
        let previous = self.current.as_ref().map_or(0, |h| h.ordinal);
        let ordinal = if backwards {
            if previous <= 1 {
                self.count
            } else {
                previous - 1
            }
        } else {
            previous % self.count + 1
        };
        self.current = self.lookup(ordinal, line_at);
    }

    fn advance_draft(&mut self, edit: &TextEdit, back: bool) {
        self.advance(
            |i| (i == 0).then_some(edit.text.as_str()),
            Version::draft(edit),
            back,
        );
    }

    fn status(&self) -> String {
        if self.query.text.is_empty() || self.query.text != self.submitted {
            return "Enter to find".to_owned();
        }
        self.current.as_ref().map_or_else(
            || "No matches".to_owned(),
            |hit| format!("{} / {}", hit.ordinal, self.count),
        )
    }
}

impl Model {
    pub(super) fn invalidate_preview_search(&mut self) {
        if let Some(find) = self
            .find
            .as_mut()
            .filter(|find| find.version == Some(Version::Preview))
        {
            find.version = None;
            find.current = None;
            find.submitted.clear();
        }
    }

    #[cfg(test)]
    pub(crate) fn find_status(&self) -> String {
        self.find.as_ref().map_or_else(String::new, Find::status)
    }

    pub(crate) fn finding(&self) -> bool {
        self.find.is_some()
    }

    pub(crate) fn find_in_file(&mut self, drafts: &drafts::Model, tx: &mut Tx) -> bool {
        let Some(path) = self.selected_path() else {
            return false;
        };
        let selection = drafts.cursor(path).map_or("", |(edit, _)| edit.selected());
        let selected = !selection.is_empty() && !selection.contains('\n');
        if self.find.is_none() || selected {
            self.find = Some(Find::new(if selected { selection } else { "" }));
        }
        if let Some(find) = &mut self.find {
            find.query.set_selection(0, find.query.text.len());
        }
        tx.focus(INPUT, false);
        true
    }

    pub(crate) fn close_find(&mut self, drafts: &drafts::Model, tx: &mut Tx) -> bool {
        if self.find.take().is_none() {
            return false;
        }
        if let Some(path) = self.selected_path().filter(|p| drafts.cursor(p).is_some()) {
            tx.focus(super::sheet::field_key(path), false);
        } else {
            tx.focus(OPEN, true);
        }
        true
    }

    pub(super) fn reveal_hit(&mut self, tx: &mut Tx) {
        let Some(find) = self.find.as_mut() else {
            return;
        };
        if let Some((key, when)) = find.refocus.take() {
            if let Some(remaining) = when.checked_duration_since(std::time::Instant::now()) {
                tx.wake_after(remaining);
                find.refocus = Some((key, when));
            } else {
                tx.focus(key, false);
            }
        }
    }

    pub(crate) fn selected_hit(&self, drafts: &drafts::Model) -> bool {
        let Some(find) = self.find.as_ref() else {
            return false;
        };
        let Some(hit) = &find.current else {
            return false;
        };
        let Some((edit, _)) = self.selected_path().and_then(|path| drafts.cursor(path)) else {
            return false;
        };
        find.version == Some(Version::draft(edit))
            && edit.selected() == find.submitted
            && edit.focus == hit.bytes.end
    }

    pub(crate) fn advance_find(&mut self, drafts: &mut drafts::Model, back: bool, tx: &mut Tx) {
        let Some(path) = self.selected_path().map(ToOwned::to_owned) else {
            return;
        };
        let Some(find) = &mut self.find else { return };
        if let Some((edit, _)) = drafts.cursor(&path) {
            find.advance_draft(edit, back);
            if let Some(hit) = &find.current {
                drafts.select_match(&path, hit.bytes.clone());
                let key = super::sheet::field_key(&path);
                // Rune reveals the caret on a focus transition. Re-enter the
                // draft on the next frame when cycling directly from it.
                if tx.focused() == Some(key.as_str()) {
                    find.refocus = Some((
                        key,
                        std::time::Instant::now() + std::time::Duration::from_millis(16),
                    ));
                    tx.focus(INPUT, false);
                    tx.wake_after(std::time::Duration::from_millis(16));
                } else {
                    tx.focus(key, false);
                }
                return;
            }
        } else if let Load::Ready(lines) = &self.source {
            find.advance(
                |i| lines.get(i).map(|line| line.text.as_str()),
                Version::Preview,
                back,
            );
            if let Some(hit) = &find.current {
                tx.scroll_center(code::line_key(hit.line + 1));
            }
        }
        tx.focus(INPUT, false);
    }

    pub(super) fn find_mark(&self, index: usize, text: &str) -> Option<rune::Span> {
        let find = self.find.as_ref()?;
        let hit = find.current.as_ref()?;
        if find.version != Some(Version::Preview)
            || hit.line != index
            || find.submitted != find.query.text
            || text.get(hit.bytes.clone())? != find.submitted
        {
            return None;
        }
        Some(
            rune::Span::new(hit.bytes.start, hit.bytes.end)
                .bg(c(MARK), 2.)
                .bold(),
        )
    }
}

pub(super) fn trigger() -> El {
    crate::ui::button(
        OPEN,
        crate::ui::glyphs::Glyph::Search.or(&crate::ui::SEARCH),
    )
    .role("button")
    .help(OPEN)
    .on_press(|s: &mut State, tx: &mut Tx| {
        s.home.editor.find_in_file(&s.home.drafts, tx);
    })
}

fn step(s: &mut State, back: bool, tx: &mut Tx) {
    s.home.editor.advance_find(&mut s.home.drafts, back, tx);
}

fn close(s: &mut State, tx: &mut Tx) {
    s.home.editor.close_find(&s.home.drafts, tx);
}

fn control(name: &'static str, content: El) -> El {
    crate::ui::tokens::button(name)
        .help(name)
        .size(26., 26.)
        .center()
        .child(content)
}

pub(super) fn field(query: &TextEdit) -> El {
    text_input(query, TextStyle::new(13., 400.).lh(18.))
        .color(c(WHITE))
        .fill(c(ACTIVE))
        .radius(6.)
        .px(8.)
        .py(6.)
        .h(30.)
}

pub(super) fn bar(find: &Find) -> El {
    row()
        .key("file-find")
        .h(38.)
        .px(12.)
        .gap(6.)
        .items_center()
        .child(
            field(&find.query)
                .key(INPUT)
                .label("Find in file, case sensitive")
                .single_line()
                .placeholder("Find in file · case sensitive", c(SUB))
                .on_edit_opt(|s: &mut State| Some(&mut s.home.editor.find.as_mut()?.query))
                .on_input_key(|s: &mut State, event: &KeyEvent, tx: &mut Tx| {
                    match event.key {
                        Key::Enter => step(s, event.mods.shift, tx),
                        Key::Escape => close(s, tx),
                        _ => return false,
                    }
                    true
                })
                .grow(1.)
                .min_w(0.),
        )
        .child(label(&find.status(), 12., SUB))
        .child(
            control("Previous match", label("↑", 14., WHITE))
                .on_press(|s: &mut State, tx: &mut Tx| step(s, true, tx)),
        )
        .child(
            control("Next match", label("↓", 14., WHITE))
                .on_press(|s: &mut State, tx: &mut Tx| step(s, false, tx)),
        )
        .child(
            control(
                "Close file search",
                crate::ui::tokens::close_icon(16., WHITE),
            )
            .on_press(close),
        )
}

#[cfg(test)]
mod tests;
