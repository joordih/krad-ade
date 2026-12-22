use super::*;
use krad_domain::{Linger, RunnerState, SessionSpec, Settings};
use krad_protocol::RunnerShown;
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn fixture(action: Action) -> TestResult<(Running, EnvironmentData, Settings)> {
    let environment = EnvironmentName::new("local".into());
    let mut data = EnvironmentData::empty(environment.clone());
    let root = std::env::temp_dir();
    let group = data.add_group(root.clone(), None);
    data.enter_sessions();
    let session = data.new_session(Some(group), SessionSpec::default());
    let mut settings = Settings::default();
    let runner = settings
        .cloud
        .add("Build".parse()?, "ready.invalid".parse()?);
    let placement = CloudPlacement {
        runner,
        repo_dir: "/provider/repo".into(),
        worktree: "/provider/tree".into(),
        branch: "krad/topic".into(),
        origin: None,
    };
    data.current_session_mut().ok_or("missing session")?.cloud = Some(placement.clone());
    let target = Target {
        environment,
        group,
        root,
        session,
        placement,
        runner: settings.cloud.find(runner).ok_or("runner")?.clone(),
    };
    let run = Running {
        job: Job {
            target,
            action,
            reply: channel().0,
        },
        request: RequestId(42),
        since: Instant::now(),
        group: None,
        outcome: None,
        phase: Phase::Submitted,
    };
    Ok((run, data, settings))
}

#[test]
fn cloud_commands_revalidate_the_confirmed_destination() -> TestResult {
    let (run, mut data, mut settings) = fixture(Action::Push)?;
    let target = &run.job.target;
    target.check(&data, &settings)?;
    assert!(
        matches!(target.command(Action::Push),CloudCommand::Push {session,..} if session==target.session)
    );
    assert!(
        matches!(target.command(Action::Open),CloudCommand::OpenRequest {session,..} if session==target.session)
    );
    assert!(
        matches!(target.command(Action::Bring),CloudCommand::BringHome {session,..} if session==target.session)
    );
    settings.cloud.runners.clear();
    assert!(target.check(&data, &settings).is_err());
    settings.cloud.runners.push(target.runner.clone());
    data.current_session_mut()
        .ok_or("missing session")?
        .cloud
        .as_mut()
        .ok_or("missing placement")?
        .branch
        .push_str("-other");
    assert!(target.check(&data, &settings).is_err());
    Ok(())
}

#[test]
fn cloud_waits_for_matching_progress_and_result() -> TestResult {
    let (mut run, _, _) = fixture(Action::Push)?;
    let success = CloudNews::Pushed {
        branch: run.job.target.placement.branch.clone(),
    };
    run.news(&success);
    assert!(run.outcome.is_none());
    run.news(&CloudNews::Pushing);
    run.news(&CloudNews::Pushed {
        branch: "other".into(),
    });
    run.news(&CloudNews::RunnerNotReady);
    assert!(run.outcome.is_none());
    run.news(&success);
    run.observe(&EventKind::CloudNews(CloudNews::ResultFailed {
        error: "late".into(),
    }));
    assert!(matches!(run.outcome, Some(Ok(_))));
    let (mut open, _, _) = fixture(Action::Open)?;
    open.news(&CloudNews::Opening);
    open.news(&CloudNews::ResultFailed {
        error: "offline".into(),
    });
    assert_eq!(open.outcome, Some(Err("offline".into())));
    Ok(())
}

#[test]
fn cloud_retries_only_before_work_starts_on_its_own_runner() -> TestResult {
    let (mut run, _, mut settings) = fixture(Action::Bring)?;
    let other = settings
        .cloud
        .add("Other".parse()?, "other.invalid".parse()?);
    let ready = |runner| {
        EventKind::RunnerChanged(RunnerShown {
            runner,
            state: RunnerState::Ready {
                linger: Linger::Enabled,
            },
        })
    };
    run.news(&CloudNews::RunnerNotReady);
    run.observe(&EventKind::RunnerChanged(RunnerShown {
        runner: run.job.target.runner.id,
        state: RunnerState::SigningIn,
    }));
    assert!(run.outcome.is_none());
    run.observe(&ready(other));
    assert_eq!(run.phase, Phase::Connecting);
    run.observe(&ready(run.job.target.runner.id));
    assert_eq!(run.phase, Phase::Retry);
    run.phase = Phase::Resubmitted;
    run.news(&CloudNews::RunnerNotReady);
    assert!(matches!(run.outcome, Some(Err(_))));
    Ok(())
}
