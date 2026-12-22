use super::*;
use crate::{
    features::palette::TestProject,
    runtime::bridge::Bridge,
    shell::{commands, Profile},
    test_support::press,
    WINDOW,
};
use krad_domain::{CloudPlacement, EnvironmentData, SessionSpec, Settings};
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use std::time::{Duration, Instant};

#[test]
fn cloud_palette_confirms_and_rechecks_before_publication() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = TestProject::new("cloud-confirm", &["project/file.txt"])?;
    let mut settings = Settings::default();
    let runner = settings
        .cloud
        .add("Build".parse()?, "ready.invalid".parse()?);
    std::fs::write(dir.0.join("settings.json"), serde_json::to_vec(&settings)?)?;
    let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
    let group = env.add_group(dir.0.join("project").canonicalize()?, None);
    env.enter_sessions();
    env.new_session(Some(group), SessionSpec::default());
    env.current_session_mut().ok_or("session")?.cloud = Some(CloudPlacement {
        runner,
        repo_dir: "/provider/repo".into(),
        worktree: "/provider/tree".into(),
        branch: "krad/topic".into(),
        origin: None,
    });
    let mut state = State::default();
    state.home.profile = Load::Ready(Profile {
        environments: vec![env.into()],
        ..Profile::default()
    });
    state.home.open_in_group(0, 0);
    assert!(state.home.cloud_target().is_none());
    state.home.bridge =
        Bridge::for_connection(crate::runtime::connection::connect_in(&dir.0)?.ok_or("busy")?)?;
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    wait(&mut rt, |m| m.cloud_target().is_some())?;
    for op in [Action::Push, Action::Open, Action::Bring] {
        rt.update(commands::open_palette);
        rt.frame(0.);
        for key in [Key::Text(op.title().into()), Key::Enter] {
            rt.key(KeyEvent {
                key,
                mods: Mods::NONE,
            });
            rt.frame(0.01);
        }
        assert!(rt.find("cloud-dialog").is_some());
        assert!(rt.find(op.confirm()).is_some());
        press(&mut rt, CANCEL);
        assert!(matches!(rt.state.home.cloud.result, Load::Idle));
        assert!(matches!(rt.state.home.menu, Menu::Closed));
    }
    rt.update(|s, tx| s.home.open_cloud(Action::Push, tx));
    rt.frame(0.);
    press(&mut rt, Action::Push.confirm());
    wait(
        &mut rt,
        |m| matches!(&m.cloud.result,Load::Failed(e) if e.contains("changed")),
    )?;
    assert!(rt.find(CLOSE).is_some());
    Ok(())
}

fn wait(
    rt: &mut Runtime<State>,
    done: impl Fn(&Model) -> bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let since = Instant::now();
    loop {
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.01);
        if done(&rt.state.home) {
            return Ok(());
        }
        if since.elapsed() > Duration::from_secs(8) {
            return Err("cloud dialog timed out".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
