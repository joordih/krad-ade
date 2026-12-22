use super::*;
use crate::{
    runtime::{bridge::Bridge, profile::Profile},
    test_support::key,
    Page,
};

fn until(rt: &mut Runtime<State>, ready: impl Fn(&Runtime<State>) -> bool) -> TestResult {
    let deadline = Instant::now() + WAIT;
    loop {
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(POLL.as_secs_f64());
        if ready(rt) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "Unexpected variant state: {:?}",
                rt.state.home.variants.notice
            )
            .into());
        }
        std::thread::sleep(POLL);
    }
}

fn choose(rt: &mut Runtime<State>) -> TestResult {
    press(rt, "keep-B");
    press(rt, "confirm-pick");
    until(rt, |rt| rt.find("undo").is_some())
}

#[test]
fn detached_worktree_survives_undo_and_cleanup_without_stale_sidebar_groups() -> TestResult {
    let scratch = Scratch::new("detach")?;
    let data = repository(&scratch)?;
    for id in [1, ATTEMPTS] {
        std::fs::write(scratch.worktree(id).join(TRACKED), FIRST_TEXT)?;
    }
    std::fs::create_dir_all(scratch.profile())?;
    let client = InProcess::new(Engine::start(RuntimeSetup {
        save_after_client_edits: true,
        environments: EnvironmentsSetup {
            state: RuntimeState {
                environments: vec![data.clone()],
                ..Default::default()
            },
            file: Some(LayoutFile::State.path_in(&scratch.profile())),
        },
        ..RuntimeSetup::default()
    })?);
    let mut state = State::default();
    state.home.bridge = Bridge::for_client(client.clone())?;
    state.home.set_test_profile(Profile {
        environments: vec![data.into()],
        ..Profile::default()
    });
    let mut rt = Runtime::new(state, crate::view, crate::WINDOW, Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    until(&mut rt, |rt| rt.state.home.variants.can_act(NAME))?;
    rt.update(|_, tx| tx.focus("project-1", true));
    rt.frame(0.);
    key(&mut rt, rune::Key::ContextMenu);
    press(&mut rt, "Remove group…");
    press(&mut rt, "Remove project");
    until(&mut rt, |rt| {
        rt.state
            .home
            .environment()
            .is_some_and(|env| env.groups.len() == 4)
    })?;
    rt.update(|s, _| s.home.navigate(Page::Variants));
    rt.frame(0.);
    choose(&mut rt)?;
    assert_eq!(read(&scratch.base().join(TRACKED))?, WINNER_TEXT);
    press(&mut rt, "undo");
    until(&mut rt, |rt| {
        rt.find("keep-B").is_some() && rt.state.home.variants.busy.is_none()
    })?;
    assert_eq!(read(&scratch.base().join(TRACKED))?, FIRST_TEXT);
    choose(&mut rt)?;
    press(&mut rt, "cleanup");
    press(&mut rt, "confirm-cleanup");
    until(&mut rt, |rt| {
        !scratch.worktree(ATTEMPTS).exists()
            && rt.state.home.variants.busy.is_none()
            && rt
                .state
                .home
                .variants
                .mirror(NAME)
                .is_some_and(|m| m.groups.len() == 1)
    })?;
    client.handle().settle().wait_timeout(WAIT)?;
    git(
        &scratch.worktree(1),
        &[
            "show-ref",
            "--verify",
            "--quiet",
            &format!("refs/heads/{}", branch(1)),
        ],
    )?;
    assert_eq!(read(&scratch.worktree(1).join(TRACKED))?, FIRST_TEXT);
    let saved = open_layout_in(&scratch.profile()).layout.state;
    assert_eq!(saved.environments[0].groups.len(), 1);
    assert!(rt.find("project-1").is_none());
    let env = rt.state.home.environment().ok_or("lost workspace")?;
    assert_eq!(env.groups.len(), 1);
    assert_eq!(env.groups[0].root, scratch.base());
    Ok(())
}
