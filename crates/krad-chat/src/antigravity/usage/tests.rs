use super::*;

const REPLY: &str = r#"{"conversation_id":"","status":"SUCCESS","response":"Gemini Models\tWeekly Limit Remaining\t62%\n","command":{"name":"usage","data":{"description":"Within each group, models share a weekly limit and a 5-hour limit.","groups":[{"name":"Gemini Models","buckets":[{"id":"gemini-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":0.6190038919448853,"reset_time":"2026-12-08T09:45:46Z"},{"id":"gemini-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":1,"reset_time":"2026-12-03T03:45:59Z"}]},{"name":"Claude and GPT models","buckets":[{"id":"3p-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":0.2,"reset_time":"2026-12-05T13:40:51Z"},{"id":"3p-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":0,"reset_time":"1970-01-01T00:00:00Z"}]}]}}}"#;
const GEMINI: &str = "Gemini Models";
const THIRD_PARTY: &str = "Claude and GPT models";

fn read(span: &WindowSpan, scope: Option<&str>) -> Option<(u16, Option<ResetTime>, bool)> {
    let usage = antigravity_plan_usage(REPLY).unwrap_or_else(|failure| unreachable!("{failure:?}"));
    usage
        .windows
        .iter()
        .find(|window| &window.span == span && window.scope.as_deref() == scope)
        .map(|window| (window.used, window.resets_at, window.limited))
}

#[test]
fn each_group_bucket_becomes_a_scoped_window_of_the_used_share() {
    assert_eq!(
        read(&WindowSpan::Weekly, Some(GEMINI)),
        Some((38, ResetTime::parse_iso("2026-12-08T09:45:46Z"), false))
    );
    assert_eq!(
        read(&WindowSpan::FiveHours, Some(GEMINI)),
        Some((0, ResetTime::parse_iso("2026-12-03T03:45:59Z"), false))
    );
}

#[test]
fn an_epoch_reset_means_no_reset_and_an_empty_bucket_is_limited() {
    assert_eq!(
        read(&WindowSpan::FiveHours, Some(THIRD_PARTY)),
        Some((100, None, true))
    );
}

#[test]
fn the_unscoped_windows_carry_the_most_used_group_of_each_span() {
    assert_eq!(
        read(&WindowSpan::Weekly, None),
        Some((80, ResetTime::parse_iso("2026-12-05T13:40:51Z"), false))
    );
    assert_eq!(read(&WindowSpan::FiveHours, None), Some((100, None, true)));
    let usage = antigravity_plan_usage(REPLY).unwrap_or_default();
    assert_eq!(usage.windows.len(), 6);
    assert_eq!(
        usage.primary().map(|window| window.span.clone()),
        Some(WindowSpan::FiveHours)
    );
}

#[test]
fn a_failed_empty_or_foreign_reply_reads_as_its_failure() {
    assert_eq!(
        antigravity_plan_usage(r#"{"status":"ERROR","response":"Please log in to Antigravity"}"#),
        Err(UsageFailure::SignedOut)
    );
    assert_eq!(
        antigravity_plan_usage(r#"{"status":"SUCCESS","command":{"data":{"groups":[]}}}"#),
        Err(UsageFailure::NoSubscription)
    );
    assert_eq!(
        antigravity_plan_usage(r#"{"status":"SUCCESS"}"#),
        Err(UsageFailure::Unrecognised)
    );
    assert_eq!(
        antigravity_plan_usage("Gemini Models\tWeekly"),
        Err(UsageFailure::Unrecognised)
    );
}
