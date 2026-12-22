use super::*;

#[test]
fn the_selected_check_runs_only_in_each_attempt_after_start() -> TestResult {
    let scratch = Scratch::new("checks")?;
    let base = scratch.base();
    std::fs::create_dir_all(&base)?;
    std::fs::create_dir_all(scratch.profile())?;
    std::fs::write(
        base.join("Makefile"),
        "skip:\n\t@exit 1\nverify:\n\t@echo checked > checked.txt\n",
    )?;
    git(&base, &["init", "--quiet", "--initial-branch", "main"])?;
    git(&base, &["add", "--all"])?;
    git(&base, &["commit", "--quiet", "--message", "tasks"])?;
    let mut env = EnvironmentData::empty(EnvironmentName::new(NAME.to_owned()));
    env.add_group(base.clone(), None);
    env.enter_sessions();
    let fake = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../krad-chat/tests/fixtures/fake-harness/claude")
        .canonicalize()?;
    let mut settings = krad_runtime::SettingsSetup::default();
    settings
        .settings
        .harness_commands
        .insert(AgentPreset::ClaudeCode, fake.to_string_lossy().into_owned());
    let mut flow = Flow::with_settings(
        RuntimeState {
            environments: vec![env],
            ..RuntimeState::default()
        },
        &scratch.profile(),
        settings,
    )?;
    assert!(flow.rt.state.home.variants.take_task_query().is_none());
    press(&mut flow.rt, "attempt-1-remove");
    press(&mut flow.rt, "variant-harness-claude");
    press(&mut flow.rt, "variant-prompt");
    flow.rt.key(rune::KeyEvent {
        key: rune::Key::Text("Check the parser".into()),
        mods: rune::Mods::default(),
    });
    flow.rt.frame(0.);
    press(&mut flow.rt, "variant-task");
    flow.until(|m| m.tasks.items().len() == 2)
        .map_err(|_| "task catalog did not arrive")?;
    assert_eq!(flow.model().tasks.items()[1].to_string(), "make verify");
    press(&mut flow.rt, "variant-check-1");
    assert!(flow.rt.state.home.variants.take_request().is_none());
    assert!(!base.join("checked.txt").exists());
    assert!(
        flow.model().can_start(),
        "draft {:?}",
        flow.model().draft.text
    );
    assert!(
        flow.rt.find("variant-check-1").is_none(),
        "choice not applied"
    );
    wait_for_repository(&flow.client, &base)?;
    press(&mut flow.rt, "start-variant-run");
    assert!(
        flow.model().busy.is_some(),
        "start button did not enqueue request"
    );
    flow.step()?;
    assert!(
        flow.model().notice.is_none(),
        "request failed: {:?}",
        flow.model().notice
    );
    flow.until(|m| {
        m.mirror(NAME)
            .and_then(|mirror| mirror.runs.all().first())
            .is_some_and(|run| {
                run.variants
                    .iter()
                    .all(|v| v.test.is_some() && v.diff.is_some())
            })
    })?;
    let run = flow.mirrored().ok_or("missing run")?;
    assert_eq!(
        run.test.as_ref().map(ToString::to_string).as_deref(),
        Some("make verify")
    );
    assert_eq!(run.variants.len(), 2);
    for v in &run.variants {
        let tree = v.worktree.as_ref().ok_or("missing worktree")?;
        assert_eq!(read(&tree.path.join("checked.txt"))?, "checked\n");
        assert_eq!(
            v.test.as_ref().map(|t| t.verdict),
            Some(krad_domain::TestVerdict::Passed)
        );
    }
    assert!(!base.join("checked.txt").exists());
    check_worker_recovery(&mut flow, &base)
}

fn check_worker_recovery(flow: &mut Flow, base: &Path) -> TestResult {
    let original = flow.mirrored().ok_or("lost the attempts")?.clone();
    let workers = original
        .variants
        .iter()
        .filter_map(|v| v.terminal)
        .collect::<Vec<_>>();
    assert_eq!(workers.len(), 2);
    press(&mut flow.rt, "keep-B");
    press(&mut flow.rt, "confirm-pick");
    flow.until(|m| m.busy.is_none())?;
    assert_eq!(read(&base.join("checked.txt"))?, "checked\n");
    let during = flow.saved()?;
    for worker in &workers {
        assert!(during.session_of(*worker).is_some());
    }
    press(&mut flow.rt, "undo");
    flow.until(|m| m.busy.is_none())?;
    assert!(!base.join("checked.txt").exists());
    let restored = flow.mirrored().ok_or("lost the attempts")?;
    assert_eq!(restored.variants, original.variants);
    let after = flow
        .client
        .handle()
        .snapshot(krad_protocol::Scope::Runtime)
        .wait_timeout(WAIT)?;
    let env = after.environments.first().ok_or("lost the environment")?;
    for worker in workers {
        assert_eq!(env.session_of(worker), during.session_of(worker));
    }
    Ok(())
}

fn wait_for_repository(client: &InProcess, base: &Path) -> TestResult {
    let deadline = Instant::now() + WAIT;
    while Instant::now() < deadline {
        let snapshot = client
            .handle()
            .snapshot(krad_protocol::Scope::Runtime)
            .wait_timeout(WAIT)?;
        if snapshot
            .git
            .iter()
            .any(|read| read.root == base && read.git.is_some())
        {
            return Ok(());
        }
        std::thread::sleep(POLL);
    }
    Err("runtime did not detect the test repository".into())
}
