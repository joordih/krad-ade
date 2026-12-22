use krad_domain::AgentPreset;
use std::time::{Duration, SystemTime};

const SECS_PER_MINUTE: u64 = 60;
const SECS_PER_HOUR: u64 = 60 * SECS_PER_MINUTE;
const SECS_PER_DAY: u64 = 24 * SECS_PER_HOUR;
const MILLION: u64 = 1_000_000;
const TEN_THOUSAND: u64 = 10_000;
const THOUSAND: u64 = 1_000;
const LETTERS: u8 = 26;

pub(super) fn badge_letter(index: usize) -> String {
    u8::try_from(index)
        .ok()
        .filter(|&i| i < LETTERS)
        .map_or_else(|| (index + 1).to_string(), |i| char::from(b'A' + i).into())
}

pub(super) fn harness_key(harness: AgentPreset) -> &'static str {
    match harness {
        AgentPreset::ClaudeCode => "variant-harness-claude",
        AgentPreset::Codex => "variant-harness-codex",
        AgentPreset::Opencode => "variant-harness-opencode",
        _ => "variant-harness-other",
    }
}

pub(super) fn format_relative(created_at: SystemTime, now: SystemTime) -> String {
    let Ok(elapsed) = now.duration_since(created_at) else {
        return "started just now".to_owned();
    };
    let secs = elapsed.as_secs();
    if secs < SECS_PER_MINUTE {
        "started just now".to_owned()
    } else if secs < SECS_PER_HOUR {
        format!("started {} min ago", secs / SECS_PER_MINUTE)
    } else if secs < SECS_PER_DAY {
        format!("started {}h ago", secs / SECS_PER_HOUR)
    } else {
        format!("started {}d ago", secs / SECS_PER_DAY)
    }
}

pub(super) fn format_elapsed(time: Duration) -> String {
    let secs = time.as_secs();
    format!("{}m {:02}s", secs / SECS_PER_MINUTE, secs % SECS_PER_MINUTE)
}

pub(super) fn format_tokens(total: u64) -> String {
    if total >= MILLION {
        let tenths = (total + 50_000) / 100_000;
        format!("{}.{}M", tenths / 10, tenths % 10)
    } else if total >= TEN_THOUSAND {
        let thousands = (total + 500) / THOUSAND;
        format!("{thousands}k")
    } else if total >= THOUSAND {
        let tenths = (total + 50) / 100;
        format!("{}.{}k", tenths / 10, tenths % 10)
    } else {
        total.to_string()
    }
}

pub(super) fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}
