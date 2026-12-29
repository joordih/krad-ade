use super::{Model, Problem};
use crate::ui::widgets::{GOLD, MUTED, RED};
use krad_domain::ProblemSeverity;
use std::ops::Range;

mod ask;
#[cfg(test)]
mod tests;

pub(super) use ask::annotation;
pub(crate) use ask::Ask;

pub(super) const INFO_BLUE: u32 = 0xa2_bc_ff;

pub(super) const fn tone(severity: ProblemSeverity) -> u32 {
    match severity {
        ProblemSeverity::Error => RED,
        ProblemSeverity::Warning => GOLD,
        ProblemSeverity::Info => INFO_BLUE,
        ProblemSeverity::Hint => MUTED,
    }
}

impl Model {
    pub(super) fn selected_problems(&self) -> &[Problem] {
        let Some(path) = self.selected_path() else {
            return &[];
        };
        let start = self
            .problems
            .partition_point(|problem| problem.path.as_deref() < Some(path));
        let tail = &self.problems[start..];
        let count = tail.partition_point(|problem| problem.path.as_deref() == Some(path));
        &tail[..count]
    }

    pub(super) fn problem_at(&self, index: usize) -> Option<&Problem> {
        self.worst_problem(self.selected_problems(), index..index.checked_add(1)?)
    }

    pub(super) fn worst_problem<'a>(
        &self,
        problems: &'a [Problem],
        rows: Range<usize>,
    ) -> Option<&'a Problem> {
        if rows.is_empty() || self.problem_lens == krad_domain::ProblemLens::Off {
            return None;
        }
        let start = problems.partition_point(|problem| problem.line <= Some(rows.start));
        problems[start..]
            .iter()
            .take_while(|problem| problem.line <= Some(rows.end))
            .filter(|problem| self.problem_lens.shows(problem.severity))
            .min_by_key(|problem| problem.severity)
    }
}
