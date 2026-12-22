use super::*;
use krad_domain::{AgentPreset, ChatChoice, WorktreeOrigin};
use krad_protocol::Scope;
use std::error::Error;

const REMOVE: &str = "Remove worktree…";
const CONFIRM: &str = "Remove worktree";

fn settle(rt: &mut Runtime<State>) {
    let start = Instant::now();
    loop {
        wait(rt);
        if !rt.state.home.removal.pending() {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10));
    }
}

fn scene(
    env: EnvironmentData,
    client: &krad_client::InProcess,
) -> Result<Runtime<State>, Box<dyn Error>> {
    let mut state = State::default();
    state.home.bridge = Bridge::for_client(client.clone())?;
    state.home.profile = Load::Ready(Profile {
        environments: vec![env.into()],
        ..Profile::default()
    });
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    settle(&mut rt);
    Ok(rt)
}

#[test]
fn worktree_removal_keeps_chats_on_git_refusal_and_preserves_the_branch_on_success(
) -> Result<(), Box<dyn Error>> {
    let dir = crate::features::palette::TestProject::new("remove-worktree", &["base/main.rs"])?;
    let base = dir.0.join("base").canonicalize()?;
    git(&base, &["init", "-q", "-b", "main"])?;
    git(&base, &["add", "main.rs"])?;
    git(&base, &["commit", "-qm", "base"])?;
    let tree = krad_repo::add_worktree(&krad_host::HostLink::Local, &base, "trial")?.path;
    let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
    let group = env.add_group(
        tree.clone(),
        Some(WorktreeOrigin {
            repo_root: base.clone(),
            branch: "trial".into(),
        }),
    );
    env.add_group(base.clone(), None);
    let state = RuntimeState {
        environments: vec![env],
        ..RuntimeState::default()
    };
    std::fs::write(
        krad_store::LayoutFile::State.path_in(&dir.0),
        serde_json::to_vec(&state)?,
    )?;
    let conn = crate::runtime::connection::connect_in(&dir.0)?.ok_or("busy")?;
    let (env, chat) = crate::runtime::mutations::create(
        &conn.client,
        "office",
        &tree,
        AgentPreset::Gateway,
        ChatChoice::default(),
    )?;
    let mut rt = scene(env, &conn.client)?;
    press(&mut rt, "Workspaces");
    press(&mut rt, REMOVE);
    assert_eq!(focused(&rt).as_deref(), Some("Cancel"));
    press(&mut rt, "Cancel");
    assert!(tree.exists());
    let file = tree.join("main.rs");
    std::fs::write(&file, b"local edit")?;
    rt.update(commands::open_palette);
    rt.frame(0.);
    for key in [Key::Text("Remove worktree".into()), Key::Enter] {
        rt.key(KeyEvent {
            key,
            mods: Mods::NONE,
        });
        rt.frame(0.01);
    }
    press(&mut rt, CONFIRM);
    settle(&mut rt);
    assert!(rt.find("remove-project-error").is_some());
    assert_eq!(std::fs::read(&file)?, b"local edit");
    let snapshot = conn
        .client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(Duration::from_secs(10))?;
    assert!(snapshot.environments[0].nodes.iter().any(|n| n.id == chat));
    assert!(snapshot.environments[0].group(group).is_some());
    git(&tree, &["commit", "-qam", "keep local changes"])?;
    let head = git(&tree, &["rev-parse", "HEAD"])?;
    git(&tree, &["checkout", "--detach"])?;
    press(&mut rt, CONFIRM);
    settle(&mut rt);
    assert!(rt
        .state
        .home
        .removal
        .error()
        .is_some_and(|s| s.contains("Check out trial")));
    assert!(file.exists());
    git(&tree, &["checkout", "trial"])?;
    press(&mut rt, CONFIRM);
    settle(&mut rt);
    assert!(rt.find("remove-project-error").is_none());
    assert!(!tree.exists());
    assert_eq!(git(&base, &["rev-parse", "trial"])?, head);
    assert_eq!(rt.state.home.group().ok_or("missing base")?.root, base);
    press(&mut rt, "Workspaces");
    assert!(rt.find(REMOVE).is_none());
    drop(rt);
    drop(conn);
    let (layout, _) = crate::runtime::profile::read_layout(&dir.0)?;
    let saved = &layout.state.environments[0];
    assert!(saved.group(group).is_none());
    assert!(!saved.nodes.iter().any(|n| n.id == chat));
    assert_eq!(saved.groups.len(), 1);
    Ok(())
}

#[test]
fn a_shared_worktree_cannot_be_deleted_from_another_workspace() -> Result<(), Box<dyn Error>> {
    let dir = crate::features::palette::TestProject::new("shared-worktree", &["tree/src/main.rs"])?;
    let root = dir.0.join("tree");
    let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
    env.add_group(
        root.clone(),
        Some(WorktreeOrigin {
            repo_root: dir.0.join("base"),
            branch: "trial".into(),
        }),
    );
    let mut other = EnvironmentData::empty(EnvironmentName::new("another".into()));
    other.add_group(root.join("src"), None);
    let mut setup = krad_runtime::RuntimeSetup::default();
    setup.environments.state.environments = vec![env.clone(), other];
    let client = krad_client::InProcess::new(krad_runtime::Runtime::start(setup)?);
    let mut rt = scene(env, &client)?;
    press(&mut rt, "Workspaces");
    press(&mut rt, REMOVE);
    press(&mut rt, CONFIRM);
    settle(&mut rt);
    assert!(rt.find("remove-project-error").is_some());
    assert!(rt
        .state
        .home
        .removal
        .error()
        .is_some_and(|s| s.contains("Another project uses this worktree")));
    assert!(root.join("src/main.rs").exists());
    Ok(())
}
