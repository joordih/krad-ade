use krad_chat::{antigravity_conversations_in, antigravity_models, harness_health, Runner};
use krad_domain::{AgentPreset, HarnessHealth, SignIn};
use krad_host::HostLink;
use std::path::PathBuf;

const PROGRAM: &str = "agy";
const MODEL: &str = "gemini-3.8-flash-low";
const EXTENSIONS: [&str; 3] = ["", ".exe", ".cmd"];
const HOME_VARS: [&str; 2] = ["HOME", "USERPROFILE"];

fn find(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .flat_map(|dir| EXTENSIONS.map(|extension| dir.join(format!("{program}{extension}"))))
        .find(|candidate| candidate.is_file())
}

#[test]
#[ignore = "runs the real agy CLI"]
fn a_live_antigravity_lists_its_models() {
    let Some(program) = find(PROGRAM) else {
        unreachable!("{PROGRAM} must be on PATH to run this test");
    };
    let models = antigravity_models(&Runner::Native(program), &std::env::temp_dir());
    let Ok(models) = models else {
        unreachable!("agy lists its models");
    };
    assert!(
        models
            .iter()
            .any(|model| model.answers_to(MODEL) && !model.efforts.is_empty()),
        "{models:?}"
    );
}

#[test]
#[ignore = "runs the real agy CLI"]
fn a_live_antigravity_reports_its_version_and_sign_in() {
    let Some(program) = find(PROGRAM) else {
        unreachable!("{PROGRAM} must be on PATH to run this test");
    };
    let health = harness_health(
        &Runner::Native(program),
        &std::env::temp_dir(),
        AgentPreset::Antigravity,
    );
    let HarnessHealth::Found {
        version: Some(_),
        sign_in,
    } = health
    else {
        unreachable!("agy reports its version: {health:?}");
    };
    assert_eq!(sign_in, SignIn::SignedIn);
}

#[test]
#[ignore = "reads the real agy conversation list"]
fn a_live_antigravity_lists_the_conversations_of_a_folder() {
    let Some(home) = HOME_VARS.iter().find_map(std::env::var_os) else {
        unreachable!("a home folder is set");
    };
    let listed = antigravity_conversations_in(
        &HostLink::Local,
        &PathBuf::from(home),
        &std::env::temp_dir(),
    );
    let Ok(listed) = listed else {
        unreachable!("agy's conversation list reads: {listed:?}");
    };
    assert!(
        !listed.is_empty(),
        "earlier agy runs leave conversations in the temp folder"
    );
}
