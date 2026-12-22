use super::*;

#[test]
fn documentation_starts_only_after_confirmation_in_the_selected_project() -> Result<()> {
    let dir = crate::features::palette::TestProject::new(
        "generate-docs",
        &[FILE, "repo/README.md", "repo/src/lib.rs"],
    )?;
    let root = dir.0.join("repo").canonicalize()?;
    let mut rt = agent_app(&dir.0)?;
    rt.state.home.page = Page::Notes;
    open_docs(&mut rt);
    press(&mut rt, CANCEL);
    assert_eq!(
        krad_repo::read_docs_sources(&krad_host::HostLink::Local, &root)?,
        None
    );
    open_docs(&mut rt);
    press(&mut rt, "Claude Code");
    press(&mut rt, "Glossary");
    press(&mut rt, "source-0");
    press(&mut rt, "Model ID");
    rt.key(KeyEvent {
        key: Key::Text("test-model".into()),
        mods: Mods::NONE,
    });
    rt.frame(0.01);
    press(&mut rt, "Generate notes");
    wait(&mut rt);
    assert!(
        rt.state.home.menu == Menu::Closed,
        "{:?}",
        rt.state.home.templates.problem
    );
    assert_eq!(rt.state.home.start_chat.draft.text, "Keep this");
    let path = root.join("agent-args");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !path.exists() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(15));
    }
    let args = fs::read_to_string(path)?;
    assert!(args.contains("docs/notes/Docs/overview.md"), "{args}");
    assert!(args.contains("test-model"));
    assert!(!args.contains("glossary.md"));
    assert_eq!(
        krad_repo::read_docs_sources(&krad_host::HostLink::Local, &root)?,
        Some(vec!["README.md".into()])
    );
    Ok(())
}

fn open_docs(rt: &mut Runtime<State>) {
    let deadline = Instant::now() + Duration::from_secs(10);
    for key in ["vault-generate", "source-0"] {
        while rt.find(key).is_none() {
            wait(rt);
            assert!(Instant::now() < deadline, "missing {key}");
        }
        rt.settle_all();
        if key == "vault-generate" {
            press(rt, key);
        }
    }
}

#[test]
fn docs_reject_invalid_folder_and_failed_source_save_without_launching() -> Result<()> {
    let dir = crate::features::palette::TestProject::new("docs-error", &[FILE, "repo/README.md"])?;
    let root = dir.0.join("repo").canonicalize()?;
    let mut rt = agent_app(&dir.0)?;
    rt.state.home.page = Page::Notes;
    open_docs(&mut rt);
    let form = rt
        .state
        .home
        .templates
        .agent
        .docs
        .as_mut()
        .ok_or("missing form")?;
    form.folder.replace_text("../elsewhere");
    assert!(form.validate().is_err());
    form.folder.replace_text("Team/Guide");
    assert!(form.validate().is_ok());
    fs::write(root.join("docs"), "a file")?;
    rt.frame(0.);
    press(&mut rt, "Generate notes");
    wait(&mut rt);
    assert!(rt.state.home.templates.problem.is_some());
    assert!(rt.state.home.group().is_some_and(|g| g.sessions.is_empty()));
    assert_eq!(fs::read_to_string(root.join("docs"))?, "a file");
    Ok(())
}
