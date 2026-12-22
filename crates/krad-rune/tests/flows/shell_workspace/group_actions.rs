use super::{
    tests::{scene, wait},
    *,
};
use crate::{
    runtime::bridge::Bridge,
    test_support::{focused, key, press},
};
use krad_domain::{EnvironmentData, EnvironmentName};
use rune::{Key, KeyEvent, Mods};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

#[test]
fn sidebar_removes_an_empty_inactive_group_only_after_confirmation() -> Result {
    let dir =
        crate::features::palette::TestProject::new("remove-group", &["first/file", "second/file"])?;
    let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
    let first = env.add_group(dir.0.join("first"), None);
    let second = env.add_group(dir.0.join("second"), None);
    let mut rt = scene(env.clone(), Bridge::for_project(env)?);
    wait(&mut rt);
    rt.update(|s, _| s.home.select_group(1));
    rt.frame(0.);
    for action in [CANCEL, CONFIRM] {
        let ([x, y, w, h], _) = rt.presented("project-0").ok_or("missing group header")?;
        rt.secondary_down(x + w / 2., y + h / 2.);
        rt.secondary_up(x + w / 2., y + h / 2.);
        rt.frame(0.01);
        press(&mut rt, REMOVE_GROUP);
        assert_eq!(focused(&rt).as_deref(), Some(CANCEL));
        assert_eq!(rt.state.home.group().and_then(|g| g.id), Some(second));
        assert_eq!(
            rt.state.home.removal.project.as_ref().map(|p| p.group),
            Some(first)
        );
        press(&mut rt, action);
        wait(&mut rt);
    }
    assert_eq!(rt.state.home.removal.error(), None);
    assert_eq!(
        rt.state
            .home
            .environment()
            .ok_or("missing workspace")?
            .groups
            .len(),
        1
    );
    assert_eq!(rt.state.home.group().and_then(|g| g.id), Some(second));
    assert!(dir.0.join("first/file").is_file());
    Ok(())
}

#[test]
fn keyboard_menu_and_cancel_restore_the_group_row() -> Result {
    let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
    env.add_group(std::env::temp_dir(), None);
    let mut rt = scene(env.clone(), Bridge::for_project(env)?);
    wait(&mut rt);
    rt.update(|_, tx| tx.focus("project-0", true));
    rt.frame(0.);
    assert_eq!(focused(&rt).as_deref(), Some("project-0"));
    rt.key(KeyEvent {
        key: Key::Function(10),
        mods: Mods {
            shift: true,
            ..Mods::NONE
        },
    });
    rt.frame(0.01);
    assert_eq!(focused(&rt).as_deref(), Some(REMOVE_GROUP));
    key(&mut rt, Key::Enter);
    assert_eq!(focused(&rt).as_deref(), Some(CANCEL));
    key(&mut rt, Key::Text(" ".into()));
    assert_eq!(focused(&rt).as_deref(), Some("project-0"));
    key(&mut rt, Key::ContextMenu);
    assert_eq!(focused(&rt).as_deref(), Some(REMOVE_GROUP));
    rt.update(|s, tx| assert!(crate::on_key(s, &KeyEvent::from(Key::Escape), tx)));
    rt.frame(0.);
    assert_eq!(focused(&rt).as_deref(), Some("project-0"));
    Ok(())
}

#[test]
fn workspace_action_rejects_a_changed_selection() -> Result {
    let dir = crate::features::palette::TestProject::new(
        "changed-group",
        &["first/file", "second/file"],
    )?;
    let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
    env.add_group(dir.0.join("first"), None);
    env.add_group(dir.0.join("second"), None);
    let mut rt = scene(env.clone(), Bridge::for_project(env)?);
    wait(&mut rt);
    press(&mut rt, "Workspaces");
    press(&mut rt, REMOVE);
    rt.update(|s, _| s.home.group = 1);
    rt.frame(0.);
    press(&mut rt, CONFIRM);
    wait(&mut rt);
    assert_eq!(rt.state.home.removal.error(), Some(STALE));
    assert_eq!(
        rt.state
            .home
            .environment()
            .ok_or("missing workspace")?
            .groups
            .len(),
        2
    );
    Ok(())
}

#[test]
fn empty_variant_group_detaches_but_running_tests_keep_their_group() -> Result {
    use krad_domain::{AgentPreset, VariantSpec, VariantStatus, VariantWorktree, VariantsOrder};
    let dir = crate::features::palette::TestProject::new(
        "remove-variant",
        &["base/file", "variant-1-1/file"],
    )?;
    for status in [
        VariantStatus::Finished,
        VariantStatus::Working,
        VariantStatus::Testing,
    ] {
        let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
        let root = dir.0.join("base");
        let base = env.add_group(root.clone(), None);
        let path = dir.0.join("variant-1-1");
        let group = env.add_group(path.clone(), None);
        let order = VariantsOrder {
            prompt: "compare".into(),
            variants: vec![VariantSpec::new(AgentPreset::Codex, None, None); 2],
            test: None,
        };
        let id = env
            .variant_runs
            .start(base, root, order, std::time::UNIX_EPOCH)?;
        let run = env.variant_runs.run_mut(id).ok_or("missing run")?;
        run.variants[0].status = status.clone();
        run.variants[0].worktree = Some(VariantWorktree {
            path: path.clone(),
            branch: "variant-1-1".into(),
            group,
        });
        let mut rt = scene(env.clone(), Bridge::for_project(env)?);
        wait(&mut rt);
        rt.update(|_, tx| tx.focus("project-1", true));
        rt.frame(0.);
        key(&mut rt, Key::ContextMenu);
        press(&mut rt, REMOVE_GROUP);
        press(&mut rt, CONFIRM);
        wait(&mut rt);
        let saved = rt.state.home.environment().ok_or("missing workspace")?;
        let variant = &saved.variants.run(id).ok_or("missing history")?.variants[0];
        if status == VariantStatus::Testing {
            assert!(rt.state.home.removal.error().is_some());
            assert_eq!(saved.groups.len(), 2);
            assert_eq!(variant.status, status);
        } else {
            assert_eq!(rt.state.home.removal.error(), None);
            assert_eq!(saved.groups.len(), 1);
            assert_eq!(variant.status, VariantStatus::Discarded);
            assert!(variant.worktree.is_none());
        }
        assert!(path.join("file").is_file());
    }
    Ok(())
}
