use super::*;

#[test]
fn reads_five_hour_weekly_and_monthly_windows_from_billing_responses(
) -> Result<(), Box<dyn std::error::Error>> {
    let credits: CreditsResponse = serde_json::from_str(
        r#"{
            "credits": {
                "planId": "individual-pro-v1",
                "monthlyCredits": 60.0,
                "purchasedCredits": 0.0,
                "freeCredits": 0.0
            },
            "windowLimits": {
                "fiveHour": { "used": 2.5, "cap": 10.0, "resetAt": 1770000000000 },
                "weekly": { "used": 40.0, "cap": 40.0, "resetAt": 1770500000000 }
            }
        }"#,
    )?;
    let subscription: SubscriptionResponse = serde_json::from_str(
        r#"{
            "data": {
                "planId": "individual-pro-v1",
                "status": "active",
                "currentPeriodEnd": "2026-12-31T00:00:00Z"
            }
        }"#,
    )?;
    let usage = build_plan_usage(&credits, subscription.data.as_ref())
        .map_err(|error| format!("{error:?}"))?;
    assert_eq!(usage.plan.as_deref(), Some("Pro"));
    assert_eq!(usage.windows.len(), 3);
    assert_eq!(usage.windows[0].span, WindowSpan::FiveHours);
    assert_eq!(usage.windows[0].used, 25);
    assert!(!usage.windows[0].limited);
    assert_eq!(
        usage.windows[0].resets_at,
        Some(ResetTime::from_epoch_secs(1_770_000_000))
    );
    assert_eq!(usage.windows[1].span, WindowSpan::Weekly);
    assert_eq!(usage.windows[1].used, 100);
    assert!(usage.windows[1].limited);
    assert_eq!(usage.windows[2].span, WindowSpan::Monthly);
    assert_eq!(usage.windows[2].used, 25);
    assert!(!usage.windows[2].limited);
    assert!(usage.windows[2].resets_at.is_some());
    Ok(())
}

#[test]
fn reports_no_subscription_when_no_windows_are_present() {
    let credits = CreditsResponse::default();
    assert_eq!(
        build_plan_usage(&credits, None),
        Err(UsageFailure::NoSubscription)
    );
}

#[test]
fn extracts_the_api_key_from_auth_json() {
    assert_eq!(
        auth_key_from_json(r#"{"apiKey":"test-key","userName":"alice"}"#).as_deref(),
        Some("test-key")
    );
    assert_eq!(auth_key_from_json(r#"{"apiKey":"  "}"#), None);
    assert_eq!(auth_key_from_json("not json"), None);
}
