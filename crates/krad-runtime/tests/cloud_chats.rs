#[cfg(unix)]
#[path = "support/cloud.rs"]
mod cloud;
#[cfg(unix)]
#[path = "cloud_chats/hosted.rs"]
mod hosted;
#[cfg(unix)]
#[path = "cloud_chats/hosted_view.rs"]
mod hosted_view;
#[cfg(unix)]
#[path = "cloud_chats/mirror.rs"]
mod mirror;
#[cfg(unix)]
#[path = "cloud_chats/moved.rs"]
mod moved;
#[cfg(unix)]
#[path = "cloud_chats/orchestrating.rs"]
mod orchestrating;
#[cfg(unix)]
#[path = "support/repo.rs"]
mod repo;
#[cfg(unix)]
#[path = "cloud_chats/runner.rs"]
mod runner;
#[cfg(unix)]
#[path = "cloud_chats/runner_sign_in.rs"]
mod runner_sign_in;
#[cfg(unix)]
#[path = "cloud_chats/scenarios.rs"]
mod scenarios;

use std::io::Write as _;
use std::process::ExitCode;

#[cfg(unix)]
type Case = (&'static str, fn() -> cloud::TestResult);

#[cfg(unix)]
const CASES: [Case; 10] = [
    (
        "a_cloud_runner_asks_for_its_password_in_the_app_and_signs_in_with_the_answer",
        runner_sign_in::a_cloud_runner_asks_for_its_password_in_the_app_and_signs_in_with_the_answer,
    ),
    (
        "a_cloud_chat_answers_on_the_runner_reattaches_from_its_offset_and_replays_its_journal",
        scenarios::a_cloud_chat_answers_on_the_runner_reattaches_from_its_offset_and_replays_its_journal,
    ),
    (
        "a_returning_runner_replays_what_its_chat_asked_while_the_app_was_away",
        scenarios::a_returning_runner_replays_what_its_chat_asked_while_the_app_was_away,
    ),
    (
        "the_desktop_reaches_a_ready_runner_s_runtime_through_cloud_connect",
        scenarios::the_desktop_reaches_a_ready_runner_s_runtime_through_cloud_connect,
    ),
    (
        "a_client_of_this_computer_s_runtime_reaches_a_cloud_runner_through_it",
        scenarios::a_client_of_this_computer_s_runtime_reaches_a_cloud_runner_through_it,
    ),
    (
        "a_cloud_session_handed_to_the_runner_s_runtime_chats_there_and_survives_its_restart",
        hosted::a_cloud_session_handed_to_the_runner_s_runtime_chats_there_and_survives_its_restart,
    ),
    (
        "a_session_sent_to_the_cloud_moves_in_place_and_its_chat_goes_on_on_the_runner",
        moved::a_session_sent_to_the_cloud_moves_in_place_and_its_chat_goes_on_on_the_runner,
    ),
    (
        "an_agent_proposes_the_move_and_it_happens_only_when_the_user_agrees",
        moved::an_agent_proposes_the_move_and_it_happens_only_when_the_user_agrees,
    ),
    (
        "a_cloud_lead_gives_a_worker_its_own_worktree_on_the_runner",
        orchestrating::a_cloud_lead_gives_a_worker_its_own_worktree_on_the_runner,
    ),
    (
        "a_team_runs_in_a_cloud_session",
        orchestrating::a_team_runs_in_a_cloud_session,
    ),
];

#[cfg(unix)]
fn main() -> ExitCode {
    if let Some(code) = runner::serve_as_host_cli() {
        return code;
    }
    let mut out = std::io::stdout().lock();
    let mut failed = 0_usize;
    for (name, case) in CASES {
        let outcome = match case() {
            Ok(()) => "ok".to_owned(),
            Err(error) => {
                failed += 1;
                format!("FAILED: {error}")
            }
        };
        drop(writeln!(out, "test {name} ... {outcome}"));
    }
    drop(writeln!(
        out,
        "test result: {} passed; {failed} failed",
        CASES.len() - failed
    ));
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(not(unix))]
fn main() -> ExitCode {
    drop(writeln!(std::io::stdout(), "cloud chats run on Unix only"));
    ExitCode::SUCCESS
}
