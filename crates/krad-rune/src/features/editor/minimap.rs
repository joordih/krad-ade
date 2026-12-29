use super::{
    highlight::SourceLine,
    lens,
    sheet::{length, rows, Pane, Sheet},
    Model,
};
use crate::ui::{
    theme::{syntax, wash},
    widgets::{c, SUB},
};
use rune::{canvas_with_live, Drag, El, Phase, ScrollPos, Shape, Tx};
use std::{rc::Rc, sync::Arc};

const WIDTH: f32 = 84.;
const PAD_X: f32 = 10.;
const PAD_Y: f32 = 8.;
const COLUMN: f32 = 0.8;
const COLUMNS: u16 = 80;
const TAB: u16 = 4;
const ROW: f32 = 3.;
const BAR: f32 = 2.;
const MIN_THUMB: f32 = 16.;
const OPACITY: f32 = 0.6;
const THUMB_OPACITY: f32 = 0.08;
const MARK_OPACITY: f32 = 0.9;

type Stroke = (u16, u16, u32);
pub(super) type Mark = (usize, u32);

#[derive(Clone)]
pub(super) enum Lines {
    Viewed(Arc<[SourceLine]>),
    Edited(Rc<Sheet>),
}

impl Lines {
    fn count(&self) -> usize {
        match self {
            Self::Viewed(lines) => lines.len(),
            Self::Edited(sheet) => sheet.count(),
        }
    }

    fn strokes(&self, index: usize) -> Vec<Stroke> {
        match self {
            Self::Viewed(lines) => lines
                .get(index)
                .map_or_else(Vec::new, |line| strokes(&line.text, &line.spans)),
            Self::Edited(sheet) => strokes(sheet.line(index), &sheet.tones(index)),
        }
    }
}

fn strokes(text: &str, spans: &[(usize, usize, u32)]) -> Vec<Stroke> {
    let mut spans = spans.iter().peekable();
    let mut found: Vec<Stroke> = Vec::new();
    let mut column = 0;
    for (byte, ch) in text.char_indices() {
        if column >= COLUMNS {
            break;
        }
        let next = if ch == '\t' {
            column + TAB - column % TAB
        } else {
            column + 1
        };
        if !ch.is_whitespace() {
            while spans.next_if(|span| span.1 <= byte).is_some() {}
            let tone = spans
                .peek()
                .filter(|span| span.0 <= byte)
                .map_or(SUB, |span| span.2);
            match found.last_mut() {
                Some(last) if last.1 == column && last.2 == tone => last.1 = next,
                _ => found.push((column, next, tone)),
            }
        }
        column = next;
    }
    found
}

#[derive(Clone, Copy)]
struct Track {
    content: f32,
    room: f32,
    line_height: f32,
    at: ScrollPos,
}

impl Track {
    fn new(count: usize, height: f32, line_height: f32, at: ScrollPos) -> Self {
        Self {
            content: length(count, ROW),
            room: (height - 2. * PAD_Y).max(0.),
            line_height,
            at,
        }
    }

    fn progress(self) -> f32 {
        if self.at.max[1] > 0. {
            (self.at.offset[1] / self.at.max[1]).clamp(0., 1.)
        } else {
            0.
        }
    }

    fn shift(self) -> f32 {
        (self.content - self.room).max(0.) * self.progress()
    }

    fn thumb(self) -> Option<(f32, f32)> {
        if self.at.max[1] <= 0. {
            return None;
        }
        let span = self.content.min(self.room);
        let height = (self.at.viewport[1] / self.line_height * ROW)
            .max(MIN_THUMB)
            .min(span);
        Some(((span - height) * self.progress(), height))
    }

    fn pressed(self, y: f32) -> f32 {
        let y = y - PAD_Y;
        match self.thumb() {
            Some((top, height)) if (top..top + height).contains(&y) => self.at.offset[1],
            _ => {
                let line = (y + self.shift()) / ROW;
                (line * self.line_height - self.at.viewport[1] / 2.).clamp(0., self.at.max[1])
            }
        }
    }

    fn dragged(self, from: f32, travel: f32) -> f32 {
        let free = self
            .thumb()
            .map_or(0., |(_, height)| self.content.min(self.room) - height);
        if free <= 0. {
            return from;
        }
        (from + travel * self.at.max[1] / free).clamp(0., self.at.max[1])
    }
}

fn draw(lines: &Lines, marks: &[Mark], track: Track, width: f32, mut shape: Shape) -> Shape {
    let shift = track.shift();
    let first = rows(shift, ROW);
    let last = (first + rows(track.room, ROW) + 1).min(lines.count());
    let top = |line: usize| PAD_Y + length(line, ROW) - shift;
    for line in first..last {
        for (from, to, tone) in lines.strokes(line) {
            let x = PAD_X + f32::from(from) * COLUMN;
            shape = shape.rect(
                [x, top(line), f32::from(to - from) * COLUMN, BAR],
                syntax(tone).alpha(OPACITY),
            );
        }
    }
    for &(line, tone) in marks {
        if (first..last).contains(&line) {
            shape = shape.rect([0., top(line), width, BAR], c(tone).alpha(MARK_OPACITY));
        }
    }
    match track.thumb() {
        Some((y, height)) => {
            shape.rect([0., PAD_Y + y, width, height], wash().alpha(THUMB_OPACITY))
        }
        None => shape,
    }
}

pub(super) fn marks(model: &Model) -> Vec<Mark> {
    let problems = model.selected_problems();
    let mut marks: Vec<Mark> = Vec::new();
    for line in problems.iter().filter_map(|problem| problem.line) {
        let index = line.saturating_sub(1);
        if marks.last().is_some_and(|mark| mark.0 == index) {
            continue;
        }
        if let Some(worst) = model.worst_problem(problems, index..index + 1) {
            marks.push((index, lens::tone(worst.severity)));
        }
    }
    marks
}

pub(super) fn view(
    model: &Model,
    lines: Lines,
    marks: Vec<Mark>,
    pane: &Rc<Pane>,
    scroll: String,
) -> El {
    let line_height = model.line_height();
    let count = lines.count();
    let drawn = pane.clone();
    let dragged = pane.clone();
    canvas_with_live(&pane.moved, move |[width, height], _, shape| {
        let track = Track::new(count, height, line_height, drawn.at().unwrap_or_default());
        draw(&lines, &marks, track, width, shape)
    })
    .key("editor-minimap")
    .w(WIDTH)
    .h_full()
    .clip_rounded(0.)
    .on_drag_any(move |drag: &mut Drag, tx: &mut Tx| {
        let Some(at) = dragged.at() else {
            return;
        };
        let track = Track::new(count, drag.h, line_height, at);
        let offset = match drag.phase {
            Phase::Down => {
                drag.data = track.pressed(drag.y);
                drag.data
            }
            Phase::Move => track.dragged(drag.data, drag.dy),
            Phase::Up => return,
        };
        tx.scroll_to_y(scroll.clone(), offset);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::editor::highlight::KEYWORD;

    fn track(count: usize, offset: f32) -> Track {
        let mut at = ScrollPos::default();
        at.viewport[1] = 400.;
        at.max[1] = length(count, 20.) - 400.;
        at.offset[1] = offset;
        Track::new(count, 316., 20., at)
    }

    #[test]
    fn strokes_keep_indentation_tones_and_the_column_limit() {
        assert_eq!(
            strokes("\tlet é", &[(1, 4, KEYWORD)]),
            [(4, 7, KEYWORD), (8, 9, SUB)]
        );
        assert_eq!(strokes(&"x".repeat(200), &[]), [(0, COLUMNS, SUB)]);
        assert_eq!(strokes("  ", &[]), []);
    }

    #[test]
    fn thumb_covers_the_view_and_long_files_slide_under_it() {
        let short = track(50, 600.);
        assert!(short.shift().abs() < f32::EPSILON);
        assert_eq!(short.thumb(), Some((90., 60.)));
        let long = track(1000, 19_600.);
        assert!((long.shift() - 2700.).abs() < 0.01);
        assert_eq!(long.thumb(), Some((240., 60.)));
        assert_eq!(track(10, 0.).thumb(), None);
    }

    #[test]
    fn pressing_jumps_to_the_line_and_dragging_reaches_the_end() {
        let start = track(1000, 0.);
        assert!((start.pressed(PAD_Y + 10.)).abs() < f32::EPSILON);
        assert!((start.pressed(PAD_Y + 150.) - 800.).abs() < 0.01);
        assert!((start.dragged(0., 240.) - 19_600.).abs() < 0.01);
        assert!((start.dragged(0., 900.) - 19_600.).abs() < 0.01);
    }
}
