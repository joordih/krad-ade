use krad_domain::{PlanUsage, ResetTime, UsageFailure, UsageWindow, WindowSpan};
use krad_host::HostLink;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;
use ureq::Agent;

use crate::harness::engine::gateway::{AUTHORIZATION, BEARER};

const API_BASE_URL: &str = "https://api.commandcode.ai";
const WHOAMI_PATH: &str = "/v1/whoami?limits=1";
const CREDITS_PATH: &str = "/v1/billing/credits";
const SUBSCRIPTIONS_PATH: &str = "/v1/billing/subscriptions";
const ORG_ID_QUERY: &str = "?orgId=";
const API_KEY_ENV_VAR: &str = "COMMAND_CODE_API_KEY";
const CONFIG_DIR: &str = ".commandcode";
const AUTH_FILE: &str = "auth.json";
const ACTIVE_STATUS: &str = "active";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const UNAUTHORIZED: u16 = 401;
const FORBIDDEN: u16 = 403;
const TOO_MANY_REQUESTS: u16 = 429;
const FULL_PERCENT: f64 = 100.0;

struct PlanTier {
    prefix: &'static str,
    name: &'static str,
    monthly_credits: f64,
}

const PLAN_TIERS: [PlanTier; 9] = [
    PlanTier {
        prefix: "individual-provider",
        name: "Provider",
        monthly_credits: 15.0,
    },
    PlanTier {
        prefix: "individual-ultra",
        name: "Ultra",
        monthly_credits: 300.0,
    },
    PlanTier {
        prefix: "individual-pro-v1",
        name: "Pro",
        monthly_credits: 80.0,
    },
    PlanTier {
        prefix: "individual-go-v1",
        name: "Go",
        monthly_credits: 10.0,
    },
    PlanTier {
        prefix: "individual-goat",
        name: "GOAT",
        monthly_credits: 70.0,
    },
    PlanTier {
        prefix: "individual-pro",
        name: "Pro",
        monthly_credits: 30.0,
    },
    PlanTier {
        prefix: "individual-max",
        name: "Max",
        monthly_credits: 150.0,
    },
    PlanTier {
        prefix: "individual-go",
        name: "Go",
        monthly_credits: 10.0,
    },
    PlanTier {
        prefix: "teams-pro",
        name: "Teams Pro",
        monthly_credits: 40.0,
    },
];

#[derive(Deserialize)]
struct AuthFile {
    #[serde(default, rename = "apiKey")]
    api_key: Option<String>,
}

#[derive(Deserialize)]
struct WhoamiResponse {
    #[serde(default)]
    org: Option<WhoamiOrg>,
}

#[derive(Deserialize)]
struct WhoamiOrg {
    #[serde(default)]
    id: Option<String>,
}

#[derive(Deserialize, Default)]
struct CreditsResponse {
    #[serde(default)]
    credits: Option<CreditsBalance>,
    #[serde(default, rename = "windowLimits")]
    window_limits: Option<WindowLimits>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct CreditsBalance {
    #[serde(default)]
    plan_id: Option<String>,
    #[serde(default)]
    monthly_credits: Option<f64>,
    #[serde(default)]
    purchased_credits: Option<f64>,
    #[serde(default)]
    free_credits: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct WindowLimits {
    #[serde(default)]
    five_hour: Option<RollingLimit>,
    #[serde(default)]
    weekly: Option<RollingLimit>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RollingLimit {
    used: f64,
    cap: f64,
    #[serde(default)]
    reset_at: Option<u64>,
}

#[derive(Deserialize, Default)]
struct SubscriptionResponse {
    #[serde(default)]
    data: Option<SubscriptionData>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SubscriptionData {
    #[serde(default)]
    plan_id: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    current_period_end: Option<String>,
}

fn non_empty(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

fn auth_key_from_json(text: &str) -> Option<String> {
    serde_json::from_str::<AuthFile>(text)
        .ok()
        .and_then(|file| non_empty(file.api_key))
}

fn read_auth_key(link: &HostLink, home: Option<&Path>) -> Option<String> {
    if link.is_local() {
        if let Some(key) = non_empty(std::env::var(API_KEY_ENV_VAR).ok()) {
            return Some(key);
        }
    }
    let path = home?.join(CONFIG_DIR).join(AUTH_FILE);
    let bytes = link.read_all(&path).ok()?;
    let text = String::from_utf8(bytes).ok()?;
    auth_key_from_json(&text)
}

fn plan_tier(plan_id: &str) -> Option<&'static PlanTier> {
    let normalized = plan_id.to_lowercase().replace('_', "-");
    PLAN_TIERS
        .iter()
        .find(|tier| normalized.starts_with(tier.prefix))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn used_percent(used: f64, total: f64) -> Option<u16> {
    if !used.is_finite() || !total.is_finite() || total <= 0.0 {
        return None;
    }
    let percent = ((used / total) * FULL_PERCENT)
        .round()
        .clamp(0.0, FULL_PERCENT) as u16;
    Some(percent)
}

fn reset_from_ms(epoch_ms: Option<u64>) -> Option<ResetTime> {
    let secs = Duration::from_millis(epoch_ms?).as_secs();
    (secs > 0).then(|| ResetTime::from_epoch_secs(secs))
}

fn rolling_window(span: WindowSpan, limit: &RollingLimit) -> Option<UsageWindow> {
    let used = used_percent(limit.used, limit.cap)?;
    Some(UsageWindow {
        span,
        scope: None,
        used,
        resets_at: reset_from_ms(limit.reset_at),
        limited: limit.used >= limit.cap,
    })
}

fn monthly_window(
    balance: &CreditsBalance,
    subscription: Option<&SubscriptionData>,
    tier: Option<&PlanTier>,
) -> Option<UsageWindow> {
    let is_active = subscription
        .and_then(|data| data.status.as_deref())
        .is_some_and(|status| status == ACTIVE_STATUS);
    let monthly_cap = is_active.then_some(tier).flatten()?.monthly_credits;
    let monthly_remaining = balance.monthly_credits.unwrap_or(0.0).max(0.0);
    let purchased = balance.purchased_credits.unwrap_or(0.0).max(0.0);
    let free = balance.free_credits.unwrap_or(0.0).max(0.0);
    let total_remaining = monthly_remaining + purchased + free;
    let total_pool = monthly_cap.max(monthly_remaining) + purchased + free;
    let used = used_percent((total_pool - total_remaining).max(0.0), total_pool)?;
    let resets_at = subscription
        .and_then(|data| data.current_period_end.as_deref())
        .and_then(ResetTime::parse_iso);
    Some(UsageWindow {
        span: WindowSpan::Monthly,
        scope: None,
        used,
        resets_at,
        limited: total_remaining <= 0.0,
    })
}

fn build_plan_usage(
    credits: &CreditsResponse,
    subscription: Option<&SubscriptionData>,
) -> Result<PlanUsage, UsageFailure> {
    let plan_id = subscription
        .and_then(|data| data.plan_id.as_deref())
        .or_else(|| {
            credits
                .credits
                .as_ref()
                .and_then(|balance| balance.plan_id.as_deref())
        });
    let tier = plan_id.and_then(plan_tier);
    let limits = credits.window_limits.as_ref();
    let five_hour = limits
        .and_then(|limits| limits.five_hour.as_ref())
        .and_then(|limit| rolling_window(WindowSpan::FiveHours, limit));
    let weekly = limits
        .and_then(|limits| limits.weekly.as_ref())
        .and_then(|limit| rolling_window(WindowSpan::Weekly, limit));
    let monthly = credits
        .credits
        .as_ref()
        .and_then(|balance| monthly_window(balance, subscription, tier));
    let windows: Vec<UsageWindow> = [five_hour, weekly, monthly].into_iter().flatten().collect();
    if windows.is_empty() {
        return Err(UsageFailure::NoSubscription);
    }
    Ok(PlanUsage {
        plan: tier.map(|found| found.name.to_owned()),
        windows,
        alert: None,
    })
}

fn map_http_error(error: &ureq::Error) -> UsageFailure {
    match error {
        ureq::Error::StatusCode(UNAUTHORIZED | FORBIDDEN) => UsageFailure::SignedOut,
        ureq::Error::StatusCode(TOO_MANY_REQUESTS) => UsageFailure::RateLimited { retry_at: None },
        ureq::Error::Json(_) => UsageFailure::Unrecognised,
        _ => UsageFailure::Unreachable,
    }
}

fn fetch_json<T: DeserializeOwned>(
    agent: &Agent,
    path: &str,
    auth_header: &str,
) -> Result<T, UsageFailure> {
    let url = format!("{API_BASE_URL}{path}");
    let mut response = agent
        .get(&url)
        .header(AUTHORIZATION, auth_header)
        .call()
        .map_err(|error| map_http_error(&error))?;
    response
        .body_mut()
        .read_json::<T>()
        .map_err(|error| map_http_error(&error))
}

fn scoped_path(base: &str, org_id: Option<&str>) -> String {
    match org_id {
        Some(id) if !id.is_empty() => format!("{base}{ORG_ID_QUERY}{id}"),
        _ => base.to_owned(),
    }
}

/// # Errors
///
/// Fails when no Command Code credentials are found, the API rejects them,
/// rate limits the request or cannot be reached.
#[tracing::instrument(skip_all)]
pub fn read_command_code_usage(
    link: &HostLink,
    home: Option<&Path>,
) -> Result<PlanUsage, UsageFailure> {
    let api_key = read_auth_key(link, home).ok_or(UsageFailure::SignedOut)?;
    let auth_header = format!("{BEARER} {api_key}");
    let agent: Agent = Agent::config_builder()
        .timeout_global(Some(REQUEST_TIMEOUT))
        .build()
        .into();
    let whoami: WhoamiResponse = fetch_json(&agent, WHOAMI_PATH, &auth_header)?;
    let org_id = whoami.org.and_then(|org| non_empty(org.id));
    let credits_path = scoped_path(CREDITS_PATH, org_id.as_deref());
    let subscriptions_path = scoped_path(SUBSCRIPTIONS_PATH, org_id.as_deref());
    let credits: CreditsResponse = fetch_json(&agent, &credits_path, &auth_header)?;
    let subscription =
        match fetch_json::<SubscriptionResponse>(&agent, &subscriptions_path, &auth_header) {
            Ok(response) => response.data,
            Err(UsageFailure::SignedOut) => return Err(UsageFailure::SignedOut),
            Err(error) => {
                tracing::debug!(?error, "could not read Command Code subscription");
                None
            }
        };
    build_plan_usage(&credits, subscription.as_ref())
}

#[cfg(test)]
mod tests;
