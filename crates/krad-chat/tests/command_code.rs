use krad_chat::{harness_health, read_command_code_usage, Runner};
use krad_domain::{AgentPreset, HarnessHealth, SignIn};
use krad_host::HostLink;
use std::path::PathBuf;

const PROGRAM: &str = "commandcode";
const EXTENSIONS: [&str; 3] = ["", ".exe", ".cmd"];
const HOME_VARS: [&str; 2] = ["HOME", "USERPROFILE"];

fn find(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .flat_map(|dir| EXTENSIONS.map(|extension| dir.join(format!("{program}{extension}"))))
        .find(|candidate| candidate.is_file())
}

#[test]
#[ignore = "runs the real commandcode CLI"]
fn a_live_command_code_reports_its_version_and_sign_in() {
    let Some(program) = find(PROGRAM) else {
        unreachable!("{PROGRAM} must be on PATH to run this test");
    };
    let health = harness_health(
        &Runner::Native(program),
        &std::env::temp_dir(),
        AgentPreset::CommandCode,
    );
    let HarnessHealth::Found {
        version: Some(_),
        sign_in,
    } = health
    else {
        unreachable!("commandcode reports its version: {health:?}");
    };
    assert_eq!(sign_in, SignIn::SignedIn);
}

#[test]
#[ignore = "reads real Command Code plan usage from the API"]
fn a_live_command_code_reads_its_plan_usage() {
    let home = HOME_VARS
        .iter()
        .find_map(std::env::var_os)
        .map(PathBuf::from);
    let usage = read_command_code_usage(&HostLink::Local, home.as_deref());
    let Ok(usage) = usage else {
        unreachable!("commandcode plan usage reads: {usage:?}");
    };
    assert!(
        !usage.windows.is_empty(),
        "expected at least one usage window: {usage:?}"
    );
}
