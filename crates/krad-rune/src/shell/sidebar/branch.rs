use super::{LIST_GAP, ROW};
use crate::ui::theme::wash;
use rune::{canvas, El, LineCap, Path, Shape};

const TRUNK: f32 = 14.5;
const STEP: f32 = 18.;
const REACH: f32 = 8.;
const MARGIN: f32 = 2.;
const BEND: f32 = 5.;
const STROKE: f32 = 1.;
const ALPHA: f32 = 0.22;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Depth {
    Session,
    Worker,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Branch {
    pub(super) depth: Depth,
    is_first: bool,
    has_next_session: bool,
    has_next_worker: bool,
}

fn trunk(x: f32, top: f32) -> Path {
    Path::from_svg(&format!("M{x} {top}V{ROW}"))
}

fn elbow(x: f32, top: f32) -> Path {
    let middle = ROW / 2.;
    Path::from_svg(&format!(
        "M{x} {top}V{}Q{x} {middle} {} {middle}H{}",
        middle - BEND,
        x + BEND,
        x + REACH,
    ))
}

impl Branch {
    pub(super) fn of(index: usize, count: usize, is_worker: impl Fn(usize) -> bool) -> Self {
        let next = index + 1;
        Self {
            depth: if is_worker(index) {
                Depth::Worker
            } else {
                Depth::Session
            },
            is_first: index == 0,
            has_next_session: (next..count).any(|at| !is_worker(at)),
            has_next_worker: next < count && is_worker(next),
        }
    }

    pub(super) fn view(self) -> El {
        let top = if self.is_first { 0. } else { -LIST_GAP };
        let (x, continues) = match self.depth {
            Depth::Session => (TRUNK, self.has_next_session),
            Depth::Worker => (TRUNK + STEP, self.has_next_worker),
        };
        let mut paths = if continues {
            vec![elbow(x, ROW / 2. - BEND), trunk(x, top)]
        } else {
            vec![elbow(x, top)]
        };
        if self.depth == Depth::Worker && self.has_next_session {
            paths.push(trunk(TRUNK, top));
        }
        let shape = paths.iter().fold(Shape::new(), |shape, path| {
            shape.stroke_path(path, STROKE, LineCap::Butt, wash().alpha(ALPHA))
        });
        canvas(shape).size(x + REACH + MARGIN, ROW)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_session_ends_the_line_and_workers_hang_from_their_lead() {
        let workers = [false, true, true, false];
        let expected = [
            (Depth::Session, true, true),
            (Depth::Worker, true, true),
            (Depth::Worker, true, false),
            (Depth::Session, false, false),
        ];
        for (index, (depth, has_next_session, has_next_worker)) in expected.into_iter().enumerate()
        {
            assert_eq!(
                Branch::of(index, workers.len(), |at| workers[at]),
                Branch {
                    depth,
                    is_first: index == 0,
                    has_next_session,
                    has_next_worker
                }
            );
        }
    }
}
