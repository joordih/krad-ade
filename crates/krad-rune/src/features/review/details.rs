use super::{
    format::{ci_dot_color, format_duration, job_running, relative_age},
    Action, Model, FIX_BUTTON_BG,
};
use crate::{
    ui::widgets::{c, dot, hair, label, mono, space, strip, BODY, MUTED, RED, SUB, WHITE},
    State,
};
use krad_domain::review::{CiStatus, Job, MergeRequest};
use krad_protocol::{Fetched, RequestRef};
use rune::{col, el, row, El, Icon, LoopSpec, ScrollSpec};

static RUNNING: Icon = Icon::svg(
    "live-review-running",
    r##"<svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke-width="1"><circle cx="5" cy="5" r="4.5" stroke="#3a3a3a"/><path d="M1.82 1.82A4.5 4.5 0 0 1 8.18 1.82" stroke="#aeaeae"/></svg>"##,
);

const ROW_DIVIDER: u32 = 0xff_ff_ff_0a;
const FIX_BORDER: u32 = 0xf1_74_71_44;
const STAGE_WIDTH: f32 = 212.;

impl Model {
    fn fix_request(&self) -> Option<RequestRef> {
        if !self.writable()
            || self.busy.is_some()
            || self.write_pending()
            || !self.pending.is_empty()
        {
            return None;
        }
        let detail = self.active_detail()?;
        let Fetched::Ready(mr) = &detail.request else {
            return None;
        };
        let request = self.request_ref_for(detail.iid)?;
        (mr.iid == detail.iid
            && mr.head_pipeline.is_some()
            && mr.head_repository.lives_in(&request.project))
        .then_some(request)
    }

    fn fix_target(&self, id: krad_domain::review::JobId) -> Option<RequestRef> {
        let request = self.fix_request()?;
        let Fetched::Ready(jobs) = &self.active_detail()?.jobs else {
            return None;
        };
        jobs.iter()
            .any(|job| job.id == id && job.status == CiStatus::Failed)
            .then_some(request)
    }
}

fn job_card(model: &Model, job: &Job) -> El {
    let running = job_running(job.status);
    let icon = if running {
        rune::icon(&RUNNING, 10.)
            .key(format!("live-job-spin-{}", job.id))
            .looping(LoopSpec::rotation(0.8))
    } else {
        dot(ci_dot_color(Some(job.status))).ml(2.).mr(2.)
    };
    let duration = format_duration(job.duration);
    let top = strip(10.)
        .child(icon)
        .child(
            label(&job.name, 13., if running { MUTED } else { BODY })
                .grow(1.)
                .min_w(0.)
                .shrink()
                .truncate(),
        )
        .child(mono(&duration, 12., MUTED));
    let mut card = col()
        .key(format!("live-job-{}", job.id))
        .px(12.)
        .py(8.)
        .gap(8.)
        .border(1., hair())
        .radius(8.)
        .child(top);
    if job.status == CiStatus::Failed {
        let job_id = job.id;
        let Some(request) = model.fix_request() else {
            if model
                .fixing
                .as_ref()
                .is_some_and(|(request, id)| *id == job_id && model.is_current(request))
            {
                return card.child(label("Reading job log…", 12., MUTED));
            }
            return card;
        };
        let fix = row()
            .key(format!("live-review-fix-job-{job_id}"))
            .label("Fix with agent")
            .role("button")
            .focusable(true)
            .h(26.)
            .px(10.)
            .radius(6.)
            .center()
            .fill(c(FIX_BUTTON_BG))
            .border(1., crate::ui::theme::overlay(FIX_BORDER))
            .hover_fill(hair())
            .child(label("Fix with agent", 12., RED))
            .on_press(move |s: &mut State| {
                if let Some(request) = s.home.review.fix_target(job_id).filter(|r| *r == request) {
                    s.home.review.queue(Action::FixJob {
                        request,
                        job: job_id,
                    });
                }
            });
        card = card.child(fix);
    }
    card
}

pub(super) fn pipeline(model: &Model, mr: &MergeRequest) -> El {
    let Some(detail) = model.active_detail() else {
        return col()
            .grow(1.)
            .px(24.)
            .py(20.)
            .child(label("Loading pipeline…", 13., MUTED));
    };
    let jobs = match &detail.jobs {
        Fetched::Ready(jobs) => jobs,
        Fetched::Failed(message) => {
            return col()
                .grow(1.)
                .px(24.)
                .py(20.)
                .child(label(message, 13., RED).wrap());
        }
    };
    if jobs.is_empty() {
        return col().grow(1.).px(24.).py(20.).child(label(
            "No pipeline jobs recorded.",
            13.,
            MUTED,
        ));
    }
    let mut grouped: Vec<(&str, Vec<&Job>)> = Vec::new();
    for job in jobs {
        let stage_name = if job.stage.is_empty() {
            "Jobs"
        } else {
            job.stage.as_str()
        };
        if let Some((_, bucket)) = grouped.iter_mut().find(|(name, _)| *name == stage_name) {
            bucket.push(job);
        } else {
            grouped.push((stage_name, vec![job]));
        }
    }

    let mut stages = row().gap(24.).py(20.).px(24.);
    for (stage_name, stage_jobs) in grouped {
        let mut column = col()
            .w(STAGE_WIDTH)
            .gap(6.)
            .child(label(stage_name, 13., MUTED).mb(4.));
        for job in stage_jobs {
            column = column.child(job_card(model, job));
        }
        stages = stages.child(column);
    }
    let mut panel = col().grow(1.).min_h(0.).scroll(ScrollSpec::default());
    if jobs.iter().any(|job| job.status == CiStatus::Failed) {
        let hint = if model
            .project
            .as_ref()
            .is_some_and(|project| !mr.head_repository.lives_in(project))
        {
            "The source branch belongs to a fork. Agent fixes are unavailable here.".to_owned()
        } else if mr.head_pipeline.is_none() || matches!(detail.request, Fetched::Failed(_)) {
            "Refresh the request to check its current pipeline.".to_owned()
        } else {
            let name = model
                .target
                .as_ref()
                .map_or("the default agent", |t| t.harness.display_name());
            format!("Send the failed job log to the agent on {}. If needed, Krad starts a chat with {name} and opens a worktree.",mr.source_branch)
        };
        panel = panel.child(label(&hint, 12., MUTED).wrap().px(24.).pt(14.));
    }
    panel.child(row().scroll_x().child(stages))
}

pub(super) fn commits(model: &Model) -> El {
    let Some(detail) = model.active_detail() else {
        return col()
            .grow(1.)
            .px(24.)
            .py(20.)
            .child(label("Loading commits…", 13., MUTED));
    };
    let commits = match &detail.commits {
        Fetched::Ready(commits) => commits,
        Fetched::Failed(message) => {
            return col()
                .grow(1.)
                .px(24.)
                .py(20.)
                .child(label(message, 13., RED).wrap());
        }
    };
    if commits.is_empty() {
        return col()
            .grow(1.)
            .px(24.)
            .py(20.)
            .child(label("No commits found.", 13., MUTED));
    }
    let mut list = col()
        .grow(1.)
        .min_h(0.)
        .scroll(ScrollSpec::default())
        .px(16.)
        .py(12.);
    for commit in commits {
        let short = if commit.short_id.is_empty() {
            commit.id.short()
        } else {
            commit.short_id.as_str()
        };
        let when = commit
            .authored_date
            .as_deref()
            .map_or_else(String::new, relative_age);
        list = list
            .child(
                strip(12.)
                    .h(36.)
                    .px(8.)
                    .child(mono(short, 12., MUTED).w(64.))
                    .child(
                        label(&commit.title, 13., WHITE)
                            .grow(1.)
                            .min_w(0.)
                            .shrink()
                            .truncate(),
                    )
                    .child(label(&commit.author_name, 12., SUB))
                    .child(space().max_w(12.))
                    .child(label(&when, 13., MUTED)),
            )
            .child(el().h(1.).fill(crate::ui::theme::overlay(ROW_DIVIDER)));
    }
    list
}

#[cfg(test)]
#[path = "../../../tests/flows/review_pipeline.rs"]
mod tests;
