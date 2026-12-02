use krad_domain::{PlanUsage, ResetTime, UsageFailure, UsageWindow, WindowSpan};
use krad_host::local_output_within;
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

use crate::parse::usage_failure_of;
use crate::process::{harness_command, Runner};

const USAGE_ARGS: [&str; 2] = ["usage", "--json"];
const USAGE_TIMEOUT: Duration = Duration::from_secs(30);
const SUCCESS_STATUS: &str = "SUCCESS";
const FIVE_HOUR_WINDOW: &str = "5h";
const WEEKLY_WINDOW: &str = "weekly";
const FULL_PERCENT: f64 = 100.0;
const UNSET_RESET: ResetTime = ResetTime::from_epoch_secs(0);

#[derive(Deserialize)]
struct Reply {
    status: String,
    #[serde(default)]
    response: String,
    #[serde(default)]
    command: Option<Command>,
}

#[derive(Deserialize)]
struct Command {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    #[serde(default)]
    groups: Vec<Group>,
}

#[derive(Deserialize)]
struct Group {
    name: String,
    #[serde(default)]
    buckets: Vec<Bucket>,
}

#[derive(Deserialize)]
struct Bucket {
    name: String,
    window: String,
    remaining_fraction: f64,
    #[serde(default)]
    reset_time: Option<String>,
}

fn span_of(bucket: &Bucket) -> WindowSpan {
    match bucket.window.as_str() {
        FIVE_HOUR_WINDOW => WindowSpan::FiveHours,
        WEEKLY_WINDOW => WindowSpan::Weekly,
        _ => WindowSpan::Named(bucket.name.clone()),
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn bucket_window(group: &str, bucket: &Bucket) -> Option<UsageWindow> {
    if !bucket.remaining_fraction.is_finite() {
        return None;
    }
    let used = ((1.0 - bucket.remaining_fraction) * FULL_PERCENT)
        .round()
        .clamp(0.0, FULL_PERCENT) as u16;
    Some(UsageWindow {
        span: span_of(bucket),
        scope: Some(group.to_owned()),
        used,
        resets_at: bucket
            .reset_time
            .as_deref()
            .and_then(ResetTime::parse_iso)
            .filter(|reset| *reset != UNSET_RESET),
        limited: bucket.remaining_fraction <= 0.0,
    })
}

fn tightest(windows: &[UsageWindow]) -> Vec<UsageWindow> {
    let mut tightest: Vec<UsageWindow> = Vec::new();
    for window in windows {
        let unscoped = UsageWindow {
            scope: None,
            ..window.clone()
        };
        match tightest.iter_mut().find(|shown| shown.span == window.span) {
            Some(shown) if shown.used < window.used => *shown = unscoped,
            Some(_) => {}
            None => tightest.push(unscoped),
        }
    }
    tightest
}

fn antigravity_plan_usage(stdout: &str) -> Result<PlanUsage, UsageFailure> {
    let reply: Reply =
        serde_json::from_str(stdout.trim()).map_err(|_| UsageFailure::Unrecognised)?;
    if reply.status != SUCCESS_STATUS {
        return Err(usage_failure_of(&reply.response));
    }
    let groups = reply.command.ok_or(UsageFailure::Unrecognised)?.data.groups;
    let scoped: Vec<UsageWindow> = groups
        .iter()
        .flat_map(|group| {
            group
                .buckets
                .iter()
                .filter_map(|bucket| bucket_window(&group.name, bucket))
        })
        .collect();
    if scoped.is_empty() {
        return Err(UsageFailure::NoSubscription);
    }
    Ok(PlanUsage {
        plan: None,
        windows: tightest(&scoped).into_iter().chain(scoped).collect(),
        alert: None,
    })
}

/// # Errors
///
/// Fails when agy cannot be started, is signed out, reports no quota or answers in a shape the
/// app cannot read.
#[tracing::instrument(skip_all)]
pub fn read_antigravity_usage(runner: &Runner, cwd: &Path) -> Result<PlanUsage, UsageFailure> {
    let args: Vec<String> = USAGE_ARGS.iter().map(|&arg| arg.to_owned()).collect();
    let command = harness_command(runner, cwd, &args, &[]).map_err(|error| {
        tracing::debug!(%error, "cannot start agy to read its usage");
        UsageFailure::Unreachable
    })?;
    let output = local_output_within(command, USAGE_TIMEOUT).map_err(|error| {
        tracing::debug!(%error, "agy did not answer the usage request");
        UsageFailure::Unreachable
    })?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() && stdout.trim().is_empty() {
        return Err(usage_failure_of(&String::from_utf8_lossy(&output.stderr)));
    }
    antigravity_plan_usage(&stdout)
}

#[cfg(test)]
mod tests;
