use crate::ui::syntax::{detect_language, Language};
use krad_domain::{FilePatch, Hunk, HunkFingerprint, HunkLineKind, LineCount};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DiffRow {
    Gap(usize),
    Line {
        hunk: usize,
        line: usize,
        number: usize,
        pair: Option<usize>,
    },
}

pub(super) struct Prepared {
    pub(super) patch: FilePatch,
    pub(super) rows: Vec<DiffRow>,
    pub(super) gutter: f32,
    pub(super) language: Language,
    pub(super) count: LineCount,
    pub(super) fingerprints: Vec<HunkFingerprint>,
}

impl From<FilePatch> for Prepared {
    fn from(patch: FilePatch) -> Self {
        let rows = rows(patch.hunks());
        Self {
            gutter: super::gutter_width(patch.hunks()),
            language: detect_language(&patch.path),
            count: patch.line_count(),
            fingerprints: patch.fingerprints(),
            rows,
            patch,
        }
    }
}

impl Prepared {
    pub(super) fn mark(
        &self,
        hunk: usize,
        line: usize,
        pair: Option<usize>,
    ) -> Option<Range<usize>> {
        let lines = &self.patch.hunks().get(hunk)?.lines;
        let own = lines.get(line)?;
        let other = lines.get(pair?)?;
        match own.kind {
            HunkLineKind::Removed => super::changed_ranges(&own.text, &other.text).0,
            HunkLineKind::Added => super::changed_ranges(&other.text, &own.text).1,
            HunkLineKind::Context => None,
        }
    }
}

pub(super) fn pairs(hunk: &Hunk) -> Vec<Option<usize>> {
    let lines = &hunk.lines;
    let mut pairs = vec![None; lines.len()];
    let mut index = 0;
    while index < lines.len() {
        if lines[index].kind != HunkLineKind::Removed {
            index += 1;
            continue;
        }
        let removed_start = index;
        while index < lines.len() && lines[index].kind == HunkLineKind::Removed {
            index += 1;
        }
        let added_start = index;
        while index < lines.len() && lines[index].kind == HunkLineKind::Added {
            index += 1;
        }
        let paired = (added_start - removed_start).min(index - added_start);
        for offset in 0..paired {
            pairs[removed_start + offset] = Some(added_start + offset);
            pairs[added_start + offset] = Some(removed_start + offset);
        }
    }
    pairs
}

fn rows(hunks: &[Hunk]) -> Vec<DiffRow> {
    let mut rows = Vec::with_capacity(hunks.iter().map(|hunk| hunk.lines.len() + 1).sum());
    let mut next = 1;
    for (index, hunk) in hunks.iter().enumerate() {
        let gap = hunk.new_start.saturating_sub(next);
        if gap > 0 {
            rows.push(DiffRow::Gap(gap));
        }
        next = hunk.new_start;
        let pairs = pairs(hunk);
        for (line, ((number, kind, _), pair)) in super::numbered(hunk).zip(pairs).enumerate() {
            next = next.saturating_add(usize::from(kind != HunkLineKind::Removed));
            rows.push(DiffRow::Line {
                hunk: index,
                line,
                number,
                pair,
            });
        }
    }
    rows
}
