use krad_domain::{PlanUsage, ResetTime, UsageFailure, UsageWindow, WindowSpan};
use krad_host::local_output_within;
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

use crate::content::usage_failure::usage_failure_of;
use crate::transport::process::{harness_command, Runner};

const USAGE_ARGS: [&str; 2] = ["usage", "--json"];
const USAGE_TIMEOUT: Duration = Duration::from_secs(30);
const FULL_PERCENT: f64 = 100.0;
const UNSET_RESET: ResetTime = ResetTime::from_epoch_secs(0);

#[derive(Deserialize)]
enum Status {
    #[serde(rename = "SUCCESS")]
    Success,
    #[serde(other)]
    Failed,
}

#[derive(Deserialize)]
enum BucketWindow {
    #[serde(rename = "5h")]
    FiveHours,
    #[serde(rename = "weekly")]
    Weekly,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct Reply {
    status: Status,
    #[serde(default)]
    response: String,
    #[serde(default)]
    command: Option<UsageCommand>,
}

#[derive(Deserialize)]
struct UsageCommand {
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
    window: BucketWindow,
    remaining_fraction: f64,
    #[serde(default)]
    reset_time: Option<String>,
}

fn span_of(bucket: &Bucket) -> WindowSpan {
    match bucket.window {
        BucketWindow::FiveHours => WindowSpan::FiveHours,
        BucketWindow::Weekly => WindowSpan::Weekly,
        BucketWindow::Other => WindowSpan::Named(bucket.name.clone()),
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

fn most_used_per_span(windows: &[UsageWindow]) -> Vec<UsageWindow> {
    let mut most_used: Vec<UsageWindow> = Vec::new();
    for window in windows {
        let unscoped = UsageWindow {
            scope: None,
            ..window.clone()
        };
        match most_used.iter_mut().find(|shown| shown.span == window.span) {
            Some(shown) if shown.used < window.used => *shown = unscoped,
            Some(_) => {}
            None => most_used.push(unscoped),
        }
    }
    most_used
}

fn antigravity_plan_usage(stdout: &str) -> Result<PlanUsage, UsageFailure> {
    let reply: Reply =
        serde_json::from_str(stdout.trim()).map_err(|_| UsageFailure::Unrecognised)?;
    if let Status::Failed = reply.status {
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
        windows: most_used_per_span(&scoped)
            .into_iter()
            .chain(scoped)
            .collect(),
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
