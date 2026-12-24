use super::{highlight::code_spans, languages::Language};
use rune::{LiveRev, ScrollPos, Span, TextEdit};
use std::{cell::Cell, ops::Range, path::Path, rc::Rc};

const BLOCK: usize = 64;
const CHUNK: usize = 4096;
const UNMEASURED_LINES: usize = 128;

#[derive(PartialEq, Eq)]
struct Version {
    model: u64,
    revision: u64,
}

impl Version {
    fn of(edit: &TextEdit) -> Self {
        Self {
            model: edit.model_id(),
            revision: edit.content_revision(),
        }
    }
}

fn common<'a>(
    old: impl Iterator<Item = &'a [u8]>,
    new: impl Iterator<Item = &'a [u8]>,
    within: impl Fn(&[u8], &[u8]) -> usize,
) -> usize {
    let mut same = 0;
    for (old, new) in old.zip(new) {
        if old != new {
            return same + within(old, new);
        }
        same += old.len();
    }
    same
}

pub(crate) struct Sheet {
    version: Version,
    language: Language,
    text: String,
    starts: Vec<usize>,
    in_comment: Vec<bool>,
}

impl Sheet {
    fn new(path: &Path, edit: &TextEdit) -> Self {
        let mut sheet = Self {
            version: Version::of(edit),
            language: Language::from_path(path),
            text: edit.text.clone(),
            starts: Vec::new(),
            in_comment: Vec::new(),
        };
        sheet.scan(0, false, |_, _| false);
        sheet
    }

    fn scan(
        &mut self,
        mut offset: usize,
        mut open: bool,
        mut is_known: impl FnMut(usize, bool) -> bool,
    ) {
        for line in self.text[offset..].split('\n') {
            if is_known(offset, open) {
                return;
            }
            self.starts.push(offset);
            self.in_comment.push(open);
            offset += line.len() + 1;
            if self.language.uses_slash_comment() && (open || line.contains("/*")) {
                code_spans(line, self.language, &mut open);
            }
        }
    }

    fn edited(&self, edit: &TextEdit) -> Self {
        let (old, new) = (self.text.as_bytes(), edit.text.as_bytes());
        let same = common(old.chunks(CHUNK), new.chunks(CHUNK), |a, b| {
            a.iter().zip(b).take_while(|(a, b)| a == b).count()
        });
        let shortest = old.len().min(new.len());
        let tail = common(old.rchunks(CHUNK), new.rchunks(CHUNK), |a, b| {
            let pairs = a.iter().rev().zip(b.iter().rev());
            pairs.take_while(|(a, b)| a == b).count()
        })
        .min(shortest - same);
        let first = self.line_at(same);
        let (kept_from, moved_from) = (old.len() - tail, new.len() - tail);
        let mut sheet = Self {
            version: Version::of(edit),
            language: self.language,
            text: edit.text.clone(),
            starts: self.starts[..first].to_vec(),
            in_comment: self.in_comment[..first].to_vec(),
        };
        let mut rest = None;
        sheet.scan(self.starts[first], self.in_comment[first], |at, open| {
            if at <= moved_from {
                return false;
            }
            let before = at - moved_from + kept_from;
            let line = self.starts.partition_point(|&start| start < before);
            let is_known =
                self.starts.get(line) == Some(&before) && self.in_comment.get(line) == Some(&open);
            rest = is_known.then_some(line);
            is_known
        });
        if let Some(line) = rest {
            let moved = self.starts[line..].iter();
            sheet
                .starts
                .extend(moved.map(|start| start - kept_from + moved_from));
            sheet.in_comment.extend_from_slice(&self.in_comment[line..]);
        }
        sheet
    }

    fn is_current(&self, edit: &TextEdit) -> bool {
        self.version == Version::of(edit)
    }

    pub(super) fn count(&self) -> usize {
        self.starts.len()
    }

    pub(super) fn line(&self, index: usize) -> &str {
        let Some(&start) = self.starts.get(index) else {
            return "";
        };
        let end = self
            .starts
            .get(index + 1)
            .map_or(self.text.len(), |next| next - 1);
        &self.text[start..end]
    }

    pub(super) fn line_at(&self, byte: usize) -> usize {
        self.starts
            .partition_point(|&start| start <= byte)
            .saturating_sub(1)
    }

    pub(super) fn tones(&self, index: usize) -> Vec<(usize, usize, u32)> {
        let mut open = self.in_comment.get(index).copied().unwrap_or_default();
        code_spans(self.line(index), self.language, &mut open)
    }

    pub(super) fn spans(&self, lines: Range<usize>) -> Vec<Span> {
        lines
            .filter_map(|index| Some((index, *self.starts.get(index)?)))
            .flat_map(|(index, start)| {
                self.tones(index).into_iter().map(move |(from, to, tone)| {
                    Span::new(start + from, start + to).color(crate::ui::theme::syntax(tone))
                })
            })
            .collect()
    }
}

#[derive(Default)]
pub(crate) struct Pane {
    pub(super) moved: LiveRev,
    at: Cell<Option<ScrollPos>>,
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(super) fn rows(length: f32, row: f32) -> usize {
    (length / row).max(0.) as usize
}

#[allow(clippy::cast_precision_loss)]
pub(super) fn length(rows: usize, row: f32) -> f32 {
    rows as f32 * row
}

impl Pane {
    pub(super) fn at(&self) -> Option<ScrollPos> {
        self.at.get()
    }

    pub(crate) fn forget(&self) {
        self.at.set(None);
    }

    pub(super) fn window(&self, line_height: f32, count: usize) -> Range<usize> {
        let (first, visible) = self.at.get().map_or((0, UNMEASURED_LINES), |at| {
            (
                rows(at.offset[1], line_height),
                rows(at.viewport[1], line_height),
            )
        });
        let block = first / BLOCK * BLOCK;
        let end = (block + visible + 2 * BLOCK).min(count);
        block.saturating_sub(BLOCK).min(end)..end
    }

    pub(super) fn scrolled(&self, at: ScrollPos, line_height: f32) -> bool {
        let before = self.window(line_height, usize::MAX);
        self.at.set(Some(at));
        self.moved.bump();
        before != self.window(line_height, usize::MAX)
    }
}

#[derive(Clone)]
pub(crate) struct Shown {
    pub(super) sheet: Rc<Sheet>,
    pub(crate) pane: Rc<Pane>,
}

impl Shown {
    pub(crate) fn new(path: &Path, edit: &TextEdit) -> Self {
        Self {
            sheet: Rc::new(Sheet::new(path, edit)),
            pane: Rc::default(),
        }
    }

    pub(crate) fn follow(&mut self, path: &Path, edit: &TextEdit) {
        if !self.sheet.is_current(edit) {
            self.sheet = Rc::new(if self.sheet.language == Language::from_path(path) {
                self.sheet.edited(edit)
            } else {
                Sheet::new(path, edit)
            });
        }
    }
}

pub(super) fn scroll_key(path: &Path) -> String {
    format!("draft-scroll-{}", path.display())
}

pub(crate) fn field_key(path: &Path) -> String {
    format!("source-{}", path.display())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::editor::highlight::{COMMENT, KEYWORD};
    use std::path::PathBuf;

    fn at(offset: f32, viewport: f32) -> ScrollPos {
        let mut at = ScrollPos::default();
        at.offset[1] = offset;
        at.viewport[1] = viewport;
        at
    }

    #[test]
    fn spans_follow_the_text_across_edits_and_block_comments() {
        let path = PathBuf::from("a.rs");
        let mut edit = TextEdit::new("let a = 1;\n/* é\nlet b */ let c;\n");
        let mut shown = Shown::new(&path, &edit);
        assert_eq!(shown.sheet.count(), 4);
        assert_eq!(shown.sheet.line(3), "");
        assert_eq!(shown.sheet.tones(0)[0], (0, 3, KEYWORD));
        assert_eq!(shown.sheet.tones(1), [(0, 5, COMMENT)]);
        assert_eq!(
            shown.sheet.tones(2)[..2],
            [(0, 8, COMMENT), (9, 12, KEYWORD)]
        );
        let second = shown.sheet.spans(2..3);
        assert_eq!((second[0].start, second[0].end), (17, 25));
        edit.set_selection(0, 0);
        edit.insert("\n");
        shown.follow(&path, &edit);
        assert_eq!(shown.sheet.count(), 5);
        assert_eq!(shown.sheet.spans(3..4)[0].start, 18);
        assert_eq!(shown.sheet.line_at(0), 0);
        assert_eq!(shown.sheet.line_at(1), 1);
        assert_eq!(shown.sheet.line_at(edit.text.len()), 4);
    }

    #[test]
    fn an_edited_sheet_matches_one_read_from_scratch() {
        let path = PathBuf::from("a.rs");
        let start = "fn a() {}\n/* open\nstill */ let b;\n\nlet é = \"x\";\nlast";
        let len = start.len();
        let changes = [
            (0, 0, "x"),
            (0, 0, "\n\n"),
            (0, 9, ""),
            (9, 10, ""),
            (10, 12, ""),
            (12, 12, "\n"),
            (17, 17, "*/ /*"),
            (23, 25, ""),
            (len, len, "\n"),
            (len - 4, len, "/*"),
            (0, len, ""),
            (0, len, "one\ntwo"),
            (5, 5, ""),
        ];
        for (from, to, text) in changes {
            let mut edit = TextEdit::new(start);
            let mut shown = Shown::new(&path, &edit);
            edit.set_selection(from, to);
            edit.insert(text);
            shown.follow(&path, &edit);
            let fresh = Sheet::new(&path, &edit);
            assert_eq!(shown.sheet.text, fresh.text);
            assert_eq!(shown.sheet.starts, fresh.starts, "{from}..{to} {text:?}");
            assert_eq!(
                shown.sheet.in_comment, fresh.in_comment,
                "{from}..{to} {text:?}"
            );
        }
    }

    #[test]
    fn window_only_moves_when_scrolling_reaches_another_block() {
        let pane = Pane::default();
        assert_eq!(pane.window(20., 10), 0..10);
        assert!(pane.scrolled(at(0., 400.), 20.));
        assert_eq!(pane.window(20., 1000), 0..148);
        assert!(!pane.scrolled(at(20. * 63., 400.), 20.));
        assert!(pane.scrolled(at(20. * 130., 400.), 20.));
        assert_eq!(pane.window(20., 1000), 64..276);
        assert_eq!(pane.window(20., 50), 50..50);
    }
}
