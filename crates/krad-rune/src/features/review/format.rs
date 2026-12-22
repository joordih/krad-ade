use crate::ui::widgets::{GOLD, GREEN, MUTED, RED};
use krad_domain::{
    review::{Change, CiStatus, MergeRequestIid, NotePosition},
    CodeHost,
};

use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub(super) const INLINE_CODE_COLOR: u32 = 0xc3_d4_fd;
pub(super) const MODIFIED_BADGE: u32 = 0xfd_e2_80;

const AVATAR_TINTS: [u32; 5] = [0x33_30_4a, 0x2b_3a_33, 0x3a_2d_2d, 0x2d_35_3f, 0x3b_35_28];
const SECONDS_PER_MINUTE: u64 = 60;
const SECONDS_PER_HOUR: u64 = 3_600;
const SECONDS_PER_DAY: u64 = 86_400;
const DAYS_PER_MONTH: u64 = 30;
const DAYS_PER_ERA: i64 = 146_097;
const YEARS_PER_ERA: i64 = 400;
const UNIX_EPOCH_DAY_OFFSET: i64 = 719_468;
const DATE_PREFIX_LEN: usize = 10;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum DiffLineKind {
    Hunk,
    Add,
    Delete,
    Context,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct DiffRow {
    pub(super) kind: DiffLineKind,
    pub(super) display_line: Option<u32>,
    pub(super) old_line: Option<u32>,
    pub(super) new_line: Option<u32>,
    pub(super) text: String,
}

pub(super) const fn host_label(host: Option<CodeHost>) -> &'static str {
    match host {
        Some(CodeHost::Github) => "github",
        Some(CodeHost::Gitlab) => "gitlab",
        None => "remote",
    }
}

pub(super) fn request_number(host: Option<CodeHost>, iid: MergeRequestIid) -> String {
    match host {
        Some(CodeHost::Github) => format!("#{iid}"),
        Some(CodeHost::Gitlab) | None => format!("!{iid}"),
    }
}

pub(super) const fn ci_dot_color(status: Option<CiStatus>) -> u32 {
    match status {
        Some(CiStatus::Success) => GREEN,
        Some(
            CiStatus::Running
            | CiStatus::Pending
            | CiStatus::Preparing
            | CiStatus::Created
            | CiStatus::WaitingForResource
            | CiStatus::Scheduled,
        ) => GOLD,
        Some(CiStatus::Failed) => RED,
        Some(
            CiStatus::Canceled
            | CiStatus::Canceling
            | CiStatus::Skipped
            | CiStatus::Manual
            | CiStatus::Other,
        )
        | None => MUTED,
    }
}

pub(super) const fn ci_summary(status: Option<CiStatus>) -> (&'static str, u32) {
    match status {
        Some(CiStatus::Success) => ("Pipeline passed", GREEN),
        Some(CiStatus::Running) => ("Pipeline running", GOLD),
        Some(
            CiStatus::Pending
            | CiStatus::Preparing
            | CiStatus::Created
            | CiStatus::WaitingForResource
            | CiStatus::Scheduled,
        ) => ("Pipeline pending", GOLD),
        Some(CiStatus::Failed) => ("Pipeline failed", RED),
        Some(CiStatus::Canceled | CiStatus::Canceling) => ("Pipeline canceled", MUTED),
        Some(CiStatus::Skipped) => ("Pipeline skipped", MUTED),
        Some(CiStatus::Manual) => ("Pipeline manual", MUTED),
        Some(CiStatus::Other) | None => ("No pipeline", MUTED),
    }
}

pub(super) const fn job_running(status: CiStatus) -> bool {
    matches!(
        status,
        CiStatus::Running
            | CiStatus::Pending
            | CiStatus::Preparing
            | CiStatus::Created
            | CiStatus::WaitingForResource
            | CiStatus::Scheduled
    )
}

pub(super) fn format_duration(seconds: Option<f64>) -> String {
    let Some(secs) = seconds else {
        return String::new();
    };
    let Ok(duration) = Duration::try_from_secs_f64(secs) else {
        return String::new();
    };
    let total = duration.as_secs();
    if total < SECONDS_PER_MINUTE {
        return format!("{total}s");
    }
    if total < SECONDS_PER_HOUR {
        let mins = total / SECONDS_PER_MINUTE;
        let rem = total % SECONDS_PER_MINUTE;
        return format!("{mins}m {rem:02}s");
    }
    let hours = total / SECONDS_PER_HOUR;
    let mins = (total % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE;
    format!("{hours}h {mins:02}m")
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let adjusted_year = year - i64::from(month <= 2);
    let era = if adjusted_year >= 0 {
        adjusted_year / YEARS_PER_ERA
    } else {
        (adjusted_year - (YEARS_PER_ERA - 1)) / YEARS_PER_ERA
    };
    let year_of_era = adjusted_year - era * YEARS_PER_ERA;
    let shifted_month = if month > 2 {
        i64::from(month) - 3
    } else {
        i64::from(month) + 9
    };
    let day_of_year = (153 * shifted_month + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * DAYS_PER_ERA + day_of_era - UNIX_EPOCH_DAY_OFFSET
}

fn parse_utc_epoch(iso: &str) -> Option<u64> {
    let trimmed = iso.trim();
    let (date, rest) = trimmed
        .split_once('T')
        .or_else(|| trimmed.split_once(' '))?;
    let mut date_parts = date.split('-');
    let year: i64 = date_parts.next()?.parse().ok()?;
    let month: u32 = date_parts.next()?.parse().ok()?;
    let day: u32 = date_parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let time = rest.split(['Z', 'z', '+', '-']).next()?.split('.').next()?;
    let mut time_parts = time.split(':');
    let hour: u64 = time_parts.next()?.parse().ok()?;
    let minute: u64 = time_parts.next()?.parse().ok()?;
    let second: u64 = time_parts.next().unwrap_or("0").parse().ok()?;
    if hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let days = u64::try_from(days_from_civil(year, month, day)).ok()?;
    days.checked_mul(SECONDS_PER_DAY)?
        .checked_add(hour * SECONDS_PER_HOUR)?
        .checked_add(minute * SECONDS_PER_MINUTE)?
        .checked_add(second)
}

pub(super) fn relative_age(iso: &str) -> String {
    let Some(then) = parse_utc_epoch(iso) else {
        return iso.get(..DATE_PREFIX_LEN).unwrap_or(iso).to_owned();
    };
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return iso.get(..DATE_PREFIX_LEN).unwrap_or(iso).to_owned();
    };
    let elapsed = now.as_secs().saturating_sub(then);
    if elapsed < SECONDS_PER_MINUTE {
        return "now".to_owned();
    }
    if elapsed < SECONDS_PER_HOUR {
        return format!("{}m", elapsed / SECONDS_PER_MINUTE);
    }
    if elapsed < SECONDS_PER_DAY {
        return format!("{}h", elapsed / SECONDS_PER_HOUR);
    }
    let days = elapsed / SECONDS_PER_DAY;
    if days < DAYS_PER_MONTH {
        return format!("{days}d");
    }
    format!("{}mo", days / DAYS_PER_MONTH)
}

pub(super) fn avatar_tint(name: &str) -> u32 {
    let sum = name
        .bytes()
        .fold(0_usize, |acc, byte| acc.wrapping_add(usize::from(byte)));
    AVATAR_TINTS[sum % AVATAR_TINTS.len()]
}

pub(super) fn avatar_initial(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .map_or_else(|| "?".to_owned(), |ch| ch.to_uppercase().to_string())
}

pub(super) const fn change_badge(change: &Change) -> (&'static str, u32) {
    if change.new_file {
        ("A", GREEN)
    } else if change.deleted_file {
        ("D", RED)
    } else if change.renamed_file {
        ("R", INLINE_CODE_COLOR)
    } else {
        ("M", MODIFIED_BADGE)
    }
}

fn patch_lines(diff: &str) -> impl Iterator<Item = &str> {
    let mut in_hunk = false;
    diff.lines().filter(move |line| {
        if line.starts_with("diff ") {
            in_hunk = false;
            return false;
        }
        in_hunk |= line.starts_with("@@ ");
        !line.starts_with("\\ ")
            && (in_hunk
                || !(line.starts_with("+++ ")
                    || line.starts_with("--- ")
                    || line.starts_with("index ")))
    })
}

pub(super) fn change_delta(diff: &str) -> String {
    let mut added = 0_usize;
    let mut removed = 0_usize;
    for line in patch_lines(diff) {
        if line.starts_with('+') {
            added += 1;
        } else if line.starts_with('-') {
            removed += 1;
        }
    }
    match (added, removed) {
        (0, 0) => String::new(),
        (a, 0) => format!("+{a}"),
        (0, d) => format!("−{d}"),
        (a, d) => format!("+{a} −{d}"),
    }
}

pub(super) fn file_display_name(change: &Change) -> &str {
    let path = if change.new_path.is_empty() {
        change.old_path.as_str()
    } else {
        change.new_path.as_str()
    };
    path.rsplit('/').next().unwrap_or(path)
}

fn parse_hunk_starts(header: &str) -> Option<(u32, u32)> {
    let rest = header.strip_prefix("@@ ")?;
    let (range, _) = rest.split_once(" @@")?;
    let mut parts = range.split_whitespace();
    let old_part = parts.next()?.strip_prefix('-')?;
    let new_part = parts.next()?.strip_prefix('+')?;
    let old_start = old_part.split(',').next()?.parse().ok()?;
    let new_start = new_part.split(',').next()?.parse().ok()?;
    Some((old_start, new_start))
}

pub(super) fn parse_diff_lines(diff: &str) -> Vec<DiffRow> {
    let mut rows = Vec::new();
    let mut old_line = 1_u32;
    let mut new_line = 1_u32;
    for line in patch_lines(diff) {
        if line.starts_with("@@ ") {
            if let Some((old_start, new_start)) = parse_hunk_starts(line) {
                old_line = old_start;
                new_line = new_start;
            }
            rows.push(DiffRow {
                kind: DiffLineKind::Hunk,
                display_line: None,
                old_line: None,
                new_line: None,
                text: line.to_owned(),
            });
            continue;
        }
        if let Some(code) = line.strip_prefix('+') {
            rows.push(DiffRow {
                kind: DiffLineKind::Add,
                display_line: Some(new_line),
                old_line: None,
                new_line: Some(new_line),
                text: code.to_owned(),
            });
            new_line = new_line.saturating_add(1);
        } else if let Some(code) = line.strip_prefix('-') {
            rows.push(DiffRow {
                kind: DiffLineKind::Delete,
                display_line: Some(old_line),
                old_line: Some(old_line),
                new_line: None,
                text: code.to_owned(),
            });
            old_line = old_line.saturating_add(1);
        } else {
            let code = line.strip_prefix(' ').unwrap_or(line);
            rows.push(DiffRow {
                kind: DiffLineKind::Context,
                display_line: Some(new_line),
                old_line: Some(old_line),
                new_line: Some(new_line),
                text: code.to_owned(),
            });
            old_line = old_line.saturating_add(1);
            new_line = new_line.saturating_add(1);
        }
    }
    rows
}

pub(super) fn position_label(pos: &NotePosition) -> String {
    let path = pos
        .new_path
        .as_deref()
        .or(pos.old_path.as_deref())
        .unwrap_or("");
    let short = path.rsplit('/').next().unwrap_or(path);
    match pos.new_line.or(pos.old_line) {
        Some(line) if !short.is_empty() => format!("{short}:{line}"),
        _ => short.to_owned(),
    }
}
