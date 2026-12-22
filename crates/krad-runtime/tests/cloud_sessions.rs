#![cfg(unix)]

#[path = "support/cloud.rs"]
mod cloud;
#[path = "support/repo.rs"]
mod repo;

use cloud::{
    cloned_with_remote, create_cloud_session, environment, environment_data, install_id, news,
    send, start, temp_folder, until, use_fake_runner, Started, TestResult, RUNNER,
};
use futures::executor::block_on;
use krad_domain::{AgentPreset, Prompt, RunnerCli, RunnerLogin};
use krad_host::{APP_DIR, HOST_CLI_BUILD, HOST_CLI_PROGRAM};
use krad_protocol::{
    CloudCommand, CloudNews, CloudReach, Command, EventKind, FirstChat, Reply, RunnerCommand, Scope,
};
use repo::{committed_repo, git};
use std::error::Error;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

const PAIRING: &str = "00112233445566778899aabbccddeeff";
const BRANCH_PREFIX: &str = "krad/";
const EXECUTABLE: u32 = 0o755;
const BIN_DIR: &str = "bin";
const PAIR_VERB: &str = "cloud-pair";
const FIRST_PROMPT: &str = "Fix the flaky login test";

fn install_fake_cli(runner_home: &Path) -> Result<(), Box<dyn Error>> {
    let bin = runner_home.join(APP_DIR).join(HOST_CLI_BUILD).join(BIN_DIR);
    std::fs::create_dir_all(&bin)?;
    let cli = bin.join(HOST_CLI_PROGRAM);
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in\n  --version) echo '{HOST_CLI_BUILD}' ;;\n  {PAIR_VERB}) echo '{PAIRING}' ;;\n  *) exit 0 ;;\nesac\n"
    );
    std::fs::write(&cli, script)?;
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(EXECUTABLE))?;
    Ok(())
}

fn handed_to_the_runner_s_runtime(started: &Started) -> TestResult {
    let create = CloudCommand::Create {
        environment: environment(),
        group: started.group,
        runner: RUNNER,
        reach: CloudReach::Runtime,
        first: None,
    };
    assert_eq!(
        send(&started.runtime, Command::Cloud(create))?,
        Reply::Accepted
    );
    let settled = news(&started.feed, |news| {
        matches!(
            news,
            CloudNews::NotPrepared { .. } | CloudNews::Hosted { .. }
        )
    })?;
    assert!(
        matches!(settled, CloudNews::NotPrepared { .. }),
        "a runner without a runtime is not handed the session: {settled:?}"
    );
    Ok(())
}

#[test]
fn a_runner_without_a_runtime_is_not_handed_a_session_but_one_prepared_on_its_wire_comes_home(
) -> TestResult {
    let config = temp_folder("cs-config")?;
    let runner_home = temp_folder("cs-home")?;
    use_fake_runner(&config.0, &runner_home.0);
    let origin = committed_repo("cs-origin")?;
    git(
        &origin.0,
        &["config", "receive.denyCurrentBranch", "ignore"],
    )?;
    let local = cloned_with_remote(&origin, "cs-local")?;
    let root = local.0.join("work");
    install_fake_cli(&runner_home.0)?;
    let file = config.0.join("state.json");
    let started = start(&root, install_id()?, Some(file.clone()))?;
    handed_to_the_runner_s_runtime(&started)?;
    let first = FirstChat {
        harness: AgentPreset::Codex,
        prompt: Prompt::new(FIRST_PROMPT, Vec::new()),
    };
    let (logins, opened) = create_cloud_session(&started, CloudReach::ProcessWire, Some(first))?;
    let Started {
        runtime,
        group,
        feed,
    } = started;
    let environment = environment();
    assert_eq!(logins.runner, RUNNER);
    let login_of = |cli: RunnerCli| {
        logins
            .logins
            .iter()
            .find(|known| known.cli == cli)
            .map(|known| known.login)
    };
    assert_eq!(login_of(RunnerCli::Claude), Some(RunnerLogin::SignedOut));
    assert_eq!(login_of(RunnerCli::Github), Some(RunnerLogin::SignedIn));
    assert_eq!(login_of(RunnerCli::Gitlab), Some(RunnerLogin::SignedOut));
    assert_eq!(opened.group, group);
    let [start] = opened.starts.as_slice() else {
        return Err("the cloud session did not open its one chat".into());
    };
    assert_eq!(start.harness, AgentPreset::Codex);
    assert_eq!(start.prompts, vec![Prompt::new(FIRST_PROMPT, Vec::new())]);
    let data = environment_data(&runtime)?;
    let placement = data
        .session(opened.session)
        .and_then(|session| session.cloud.clone())
        .ok_or("the opened session is not placed on the runner")?;
    assert_eq!(placement.runner, RUNNER);
    assert!(placement.branch.starts_with(BRANCH_PREFIX));
    assert!(placement.worktree.starts_with(&runner_home.0));
    assert!(placement.worktree.join(repo::TRACKED).is_file());

    verify_placement(&runtime, &file, opened.session, &placement)?;
    verify_publication(
        &runtime,
        &feed,
        &origin.0,
        opened.session,
        &placement.branch,
    )?;

    let has_git = block_on(runtime.snapshot(Scope::Runtime))?
        .git
        .iter()
        .any(|read| read.root == root && read.git.is_some());
    if !has_git {
        until(&feed, |kind| match kind {
            EventKind::GitRead(read) if read.root == root && read.git.is_some() => Some(()),
            _ => None,
        })?;
    }

    let home = CloudCommand::BringHome {
        environment,
        session: opened.session,
    };
    assert_eq!(send(&runtime, Command::Cloud(home))?, Reply::Accepted);
    let brought = news(&feed, |news| {
        matches!(news, CloudNews::BroughtHome { .. } | CloudNews::NoRepo)
    })?;
    assert_eq!(
        brought,
        CloudNews::BroughtHome {
            branch: placement.branch.clone()
        }
    );
    verify_saved(&runtime, &file)?;

    assert_eq!(
        send(
            &runtime,
            Command::Runner(RunnerCommand::Remove { runner: RUNNER })
        )?,
        Reply::Accepted
    );
    Ok(())
}

fn verify_saved(runtime: &krad_runtime::RuntimeHandle, file: &Path) -> TestResult {
    let current = environment_data(runtime)?;
    assert_eq!(current.groups.len(), 2);
    runtime
        .settle()
        .wait_timeout(std::time::Duration::from_secs(10))?;
    let saved: krad_domain::RuntimeState = serde_json::from_slice(&std::fs::read(file)?)?;
    assert_eq!(
        saved
            .environments
            .first()
            .ok_or("missing environment")?
            .groups,
        current.groups
    );

    Ok(())
}

fn verify_publication(
    runtime: &krad_runtime::RuntimeHandle,
    feed: &std::sync::mpsc::Receiver<krad_protocol::Feed>,
    origin: &Path,
    session: krad_domain::SessionId,
    branch: &str,
) -> TestResult {
    let environment = environment();
    let push = CloudCommand::Push {
        environment: environment.clone(),
        session,
    };
    assert_eq!(send(runtime, Command::Cloud(push))?, Reply::Accepted);
    let pushed = news(feed, |news| matches!(news, CloudNews::Pushed { .. }))?;
    assert_eq!(
        pushed,
        CloudNews::Pushed {
            branch: branch.to_owned()
        }
    );
    git(origin, &["rev-parse", "--verify", "--quiet", branch])?;

    let open = CloudCommand::OpenRequest {
        environment,
        session,
    };
    assert_eq!(send(runtime, Command::Cloud(open))?, Reply::Accepted);
    let result = news(feed, |item| matches!(item, CloudNews::RequestOpened { .. }))?;
    assert!(matches!(result, CloudNews::ResultFailed { .. }));
    Ok(())
}

fn verify_placement(
    runtime: &krad_runtime::RuntimeHandle,
    file: &Path,
    session: krad_domain::SessionId,
    placement: &krad_domain::CloudPlacement,
) -> TestResult {
    runtime
        .settle()
        .wait_timeout(std::time::Duration::from_secs(10))?;
    let saved: krad_domain::RuntimeState = serde_json::from_slice(&std::fs::read(file)?)?;
    assert_eq!(
        saved
            .environments
            .first()
            .and_then(|env| env.session(session))
            .and_then(|s| s.cloud.as_ref()),
        Some(placement)
    );
    Ok(())
}
