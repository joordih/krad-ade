use krad_domain::ResumeId;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use super::super::one_off::{
    delete_with, list_with, logout_with, offers_with, request_cwd, status_with, OneOffError,
};
use super::fake::{connection_with, raw_connection, CWD};
use crate::harness::acp::setup::AgentCapabilities;
use crate::transport::process::Runner;

const SHARED_BUDGET: Duration = Duration::from_secs(1);
const FIRST_PAGE_DELAY: Duration = Duration::from_millis(600);

fn capabilities(value: Value) -> AgentCapabilities {
    serde_json::from_value(value).unwrap_or_else(|error| unreachable!("capabilities read: {error}"))
}

fn resume(text: &str) -> ResumeId {
    text.parse()
        .unwrap_or_else(|_| unreachable!("{text} is a resume id"))
}

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

#[test]
fn status_and_logout_are_never_sent_when_the_agent_does_not_offer_them() {
    let (connection, agent) = raw_connection();
    let caps = capabilities(json!({}));
    let status = status_with(&connection, &caps, deadline());
    assert!(
        matches!(status, Ok(ref info) if info.status.is_none() && !info.can_logout),
        "{status:?}"
    );
    assert!(agent.sent_nothing());
    let logout = logout_with(&connection, &caps, deadline());
    assert!(matches!(logout, Err(OneOffError::Message(text)) if text.contains("cannot sign out")));
    assert!(agent.sent_nothing());
}

#[test]
fn status_reads_the_state_and_accounts_without_printing_personal_data() {
    let (connection, mut agent) = raw_connection();
    let caps = capabilities(json!({"auth": {"status": {}, "logout": {}}}));
    let worker = thread::spawn(move || status_with(&connection, &caps, deadline()));
    let request = agent.expect("auth/status");
    assert_eq!(request["params"], json!({}));
    agent.reply(
        &request,
        &json!({
            "state": "authenticated",
            "accounts": [{
                "label": "Claude Max",
                "description": "Subscription",
                "active": true,
                "name": "Ada Lovelace",
                "email": "ada@example.test",
                "organization": "Analytical Engines"
            }]
        }),
    );
    let info = worker
        .join()
        .unwrap_or_else(|_| unreachable!("the worker finishes"))
        .unwrap_or_else(|error| unreachable!("the status reads: {error:?}"));
    assert!(info.can_logout);
    let shown = format!("{info:?}");
    for hidden in ["Ada Lovelace", "ada@example.test", "Analytical Engines"] {
        assert!(!shown.contains(hidden), "{shown}");
    }
    let status = info
        .status
        .unwrap_or_else(|| unreachable!("the status is reported"));
    assert_eq!(status.state, krad_domain::AcpAuthState::Authenticated);
    assert_eq!(status.accounts.len(), 1);
    assert_eq!(status.accounts[0].label, "Claude Max");
    assert!(agent.sent_nothing());
}

#[test]
fn status_reads_an_unknown_state_as_unknown() {
    let (connection, mut agent) = raw_connection();
    let caps = capabilities(json!({"auth": {"status": {}}}));
    let worker = thread::spawn(move || status_with(&connection, &caps, deadline()));
    let request = agent.expect("auth/status");
    agent.reply(&request, &json!({"state": "_vendor_state"}));
    let info = worker
        .join()
        .unwrap_or_else(|_| unreachable!("the worker finishes"))
        .unwrap_or_else(|error| unreachable!("the status reads: {error:?}"));
    assert_eq!(
        info.status.map(|status| status.state),
        Some(krad_domain::AcpAuthState::Unknown)
    );
    assert!(!info.can_logout);
}

#[test]
fn logout_runs_only_when_offered_and_reports_refusals_and_success() {
    let (connection, mut agent) = raw_connection();
    let caps = capabilities(json!({"auth": {"logout": {}}}));
    let worker = thread::spawn(move || logout_with(&connection, &caps, deadline()));
    let request = agent.expect("logout");
    assert_eq!(request["params"], json!({}));
    agent.fail(&request, -32000, "Authentication required");
    let refused = worker
        .join()
        .unwrap_or_else(|_| unreachable!("the worker finishes"));
    assert!(matches!(refused, Err(OneOffError::SignIn)));

    let (connection, mut agent) = raw_connection();
    let caps = capabilities(json!({"auth": {"logout": {}}}));
    let worker = thread::spawn(move || logout_with(&connection, &caps, deadline()));
    let request = agent.expect("logout");
    agent.reply(&request, &json!({}));
    let done = worker
        .join()
        .unwrap_or_else(|_| unreachable!("the worker finishes"));
    assert!(done.is_ok());
    assert!(agent.sent_nothing());
}

#[test]
fn a_one_off_connection_declines_url_requests() {
    let (_connection, mut agent) = connection_with(super::super::one_off::OneOff);
    agent.ask(
        "el-url",
        "elicitation/create",
        &json!({
            "message": "Authorize",
            "mode": "url",
            "requestId": "req-1",
            "elicitationId": "el-1",
            "url": "https://login.example.test/connect"
        }),
    );
    let reply = agent.next();
    assert_eq!(reply["id"], "el-url");
    assert_eq!(reply["result"], json!({"action": "decline"}));
}

#[test]
fn options_are_used_instead_of_creating_a_session_when_advertised() {
    let (connection, mut agent) = raw_connection();
    let caps = capabilities(json!({"sessionCapabilities": {"options": {}}}));
    let worker = thread::spawn(move || offers_with(&connection, &caps, Path::new(CWD), deadline()));
    let request = agent.expect("session/options");
    assert_eq!(request["params"], json!({"cwd": CWD}));
    agent.reply(
        &request,
        &json!({
            "configOptions": [
                {"id": "mode", "name": "Mode", "category": "mode", "type": "select",
                 "currentValue": "ask",
                 "options": [{"value": "ask", "name": "Ask"}, {"value": "code", "name": "Code"}]},
                {"id": "model", "name": "Model", "category": "model", "type": "select",
                 "currentValue": "one", "options": [{"value": "one", "name": "One"}]}
            ]
        }),
    );
    let offered = worker
        .join()
        .unwrap_or_else(|_| unreachable!("the worker finishes"))
        .unwrap_or_else(|_| unreachable!("the options are offered"));
    assert_eq!(
        offered.modes.as_ref().map(|modes| modes.current.0.as_str()),
        Some("ask")
    );
    assert_eq!(
        offered
            .models
            .iter()
            .map(|model| model.value.as_str())
            .collect::<Vec<_>>(),
        ["one"]
    );
    assert!(agent.sent_nothing());
}

#[test]
fn offers_without_the_options_capability_create_a_session_once() {
    let (connection, mut agent) = raw_connection();
    let caps = capabilities(json!({}));
    let worker = thread::spawn(move || offers_with(&connection, &caps, Path::new(CWD), deadline()));
    let request = agent.expect("session/new");
    assert_eq!(request["params"], json!({"cwd": CWD, "mcpServers": []}));
    agent.reply(
        &request,
        &json!({
            "sessionId": "sess_1",
            "configOptions": [
                {"id": "model", "name": "Model", "category": "model", "type": "select",
                 "currentValue": "one", "options": [{"value": "one", "name": "One"}]}
            ]
        }),
    );
    let offered = worker
        .join()
        .unwrap_or_else(|_| unreachable!("the worker finishes"))
        .unwrap_or_else(|_| unreachable!("the session offers models"));
    assert_eq!(offered.models.len(), 1);
    assert!(agent.sent_nothing());
}

#[test]
fn listing_pages_until_a_repeated_cursor_and_drops_other_folders() {
    let (connection, mut agent) = raw_connection();
    let caps = capabilities(json!({
        "loadSession": true,
        "sessionCapabilities": {"list": {}, "delete": {}, "resume": {}}
    }));
    let worker = thread::spawn(move || list_with(&connection, &caps, Path::new(CWD), deadline()));
    let first = agent.expect("session/list");
    assert_eq!(first["params"], json!({"cwd": CWD}));
    agent.reply(
        &first,
        &json!({
            "sessions": [
                {"sessionId": "sess_1", "cwd": CWD, "title": "First", "updatedAt": "2025-10-29T14:22:15Z"},
                {"sessionId": "sess_elsewhere", "cwd": "/elsewhere", "title": "Other"}
            ],
            "nextCursor": "next"
        }),
    );
    let second = agent.expect("session/list");
    assert_eq!(second["params"], json!({"cwd": CWD, "cursor": "next"}));
    agent.reply(
        &second,
        &json!({
            "sessions": [{"sessionId": "sess_2", "cwd": CWD}],
            "nextCursor": "next"
        }),
    );
    let listed = worker
        .join()
        .unwrap_or_else(|_| unreachable!("the worker finishes"))
        .unwrap_or_else(|_| unreachable!("the sessions are listed"));
    assert_eq!(
        listed
            .sessions
            .iter()
            .map(|session| session.id.as_str())
            .collect::<Vec<_>>(),
        ["sess_1", "sess_2"]
    );
    assert_eq!(listed.sessions[0].title.as_deref(), Some("First"));
    assert_eq!(
        listed.sessions[0].updated_at.as_deref(),
        Some("2025-10-29T14:22:15Z")
    );
    assert!(listed.can_delete && listed.can_open);
    assert!(agent.sent_nothing());
}

#[test]
fn listing_without_the_capability_sends_nothing() {
    let (connection, agent) = raw_connection();
    let caps = capabilities(json!({}));
    let result = list_with(&connection, &caps, Path::new(CWD), deadline());
    assert!(matches!(result, Err(OneOffError::Message(text)) if text.contains("cannot list")));
    assert!(agent.sent_nothing());
}

#[test]
fn deleting_an_unknown_session_counts_as_deleted() {
    let (connection, mut agent) = raw_connection();
    let caps = capabilities(json!({"sessionCapabilities": {"delete": {}}}));
    let session = resume("sess_1");
    let worker = thread::spawn(move || delete_with(&connection, &caps, &session, deadline()));
    let request = agent.expect("session/delete");
    assert_eq!(request["params"], json!({"sessionId": "sess_1"}));
    agent.fail(&request, -32002, "Session not found");
    let result = worker
        .join()
        .unwrap_or_else(|_| unreachable!("the worker finishes"));
    assert!(result.is_ok());
    assert!(agent.sent_nothing());
}

#[test]
fn deleting_without_the_capability_sends_nothing() {
    let (connection, agent) = raw_connection();
    let caps = capabilities(json!({}));
    let session = resume("sess_1");
    let result = delete_with(&connection, &caps, &session, deadline());
    assert!(matches!(result, Err(OneOffError::Message(text)) if text.contains("cannot delete")));
    assert!(agent.sent_nothing());
}

#[test]
fn a_wsl_listing_asks_for_the_linux_folder() {
    let runner = Runner::Wsl {
        distro: "Ubuntu".to_owned(),
        program: "agent".to_owned(),
    };
    assert_eq!(
        request_cwd(&runner, Path::new(r"\\wsl$\Ubuntu\home\dev\api")),
        PathBuf::from("/home/dev/api")
    );
}

#[test]
fn an_expired_listing_deadline_stops_before_another_request() {
    let (connection, agent) = raw_connection();
    let caps = capabilities(json!({"sessionCapabilities": {"list": {}}}));
    let expired = Instant::now()
        .checked_sub(Duration::from_secs(1))
        .unwrap_or_else(Instant::now);
    let result = list_with(&connection, &caps, Path::new(CWD), expired);
    assert!(
        matches!(result, Err(OneOffError::Message(text)) if text.contains("did not answer in time"))
    );
    assert!(agent.sent_nothing());
}

#[test]
fn listing_pages_share_one_deadline() {
    let (connection, mut agent) = raw_connection();
    let caps = capabilities(json!({
        "sessionCapabilities": {"list": {}}
    }));
    let shared_deadline = Instant::now() + SHARED_BUDGET;
    let began = Instant::now();
    let worker =
        thread::spawn(move || list_with(&connection, &caps, Path::new(CWD), shared_deadline));
    let first = agent.expect("session/list");
    thread::sleep(FIRST_PAGE_DELAY);
    agent.reply(
        &first,
        &json!({
            "sessions": [{"sessionId": "sess_1", "cwd": CWD}],
            "nextCursor": "page-2"
        }),
    );
    let _second = agent.expect("session/list");
    let result = worker
        .join()
        .unwrap_or_else(|_| unreachable!("the worker finishes"));
    let elapsed = began.elapsed();
    assert!(
        matches!(
            result,
            Err(
                OneOffError::Acp(crate::harness::acp::connection::AcpError::Timeout)
                    | OneOffError::Message(_)
            )
        ),
        "expected a timeout error, got {result:?}"
    );
    assert!(
        elapsed < FIRST_PAGE_DELAY + SHARED_BUDGET,
        "second page got a fresh deadline instead of sharing the first: {elapsed:?}"
    );
}
