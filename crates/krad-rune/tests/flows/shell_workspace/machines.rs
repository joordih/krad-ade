use super::*;
use crate::runtime::extensions::{HostKind, MachineChoice};
use krad_domain::ExtensionMachine;
use krad_extensions::api::protocol::MachineState;

const CREATE_WORKSPACE: &str = "Create workspace";
const NOT_INSTALLED: &str =
    "web · docker is not installed; add it again in Settings to reach this machine";

fn choice(id: &str, state: MachineState) -> MachineChoice {
    MachineChoice {
        machine: ExtensionMachine {
            extension: "docker".into(),
            kind: "container".into(),
            id: id.into(),
            label: id.into(),
        },
        detail: None,
        state,
    }
}

fn is_left_unconnected(home: &Model) -> bool {
    home.environment().is_some_and(|env| {
        home.bridge.ssh_state(env) == Some(&krad_protocol::HostState::NotShown)
            && home.shown_remote.as_ref() != Some(&env.id)
    })
}

fn until(rt: &mut Runtime<State>, what: &str, done: impl Fn(&Runtime<State>) -> bool) {
    let start = Instant::now();
    while !done(rt) {
        assert!(start.elapsed() < Duration::from_secs(10), "never: {what}");
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        assert!(
            !is_left_unconnected(&rt.state.home),
            "a shown machine waits for another poll to connect"
        );
        rt.frame(0.01);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_machine_becomes_a_workspace_that_says_why_it_cannot_be_reached(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = crate::features::palette::TestProject::new("machine-workspace", &["first/main.rs"])?;
    let env = EnvironmentData::empty(EnvironmentName::new("office".into()));
    let file = krad_store::LayoutFile::State.path_in(&dir.0);
    let saved = RuntimeState {
        environments: vec![env.clone()],
        ..RuntimeState::default()
    };
    std::fs::write(&file, serde_json::to_vec(&saved)?)?;
    let conn = crate::runtime::connection::connect_in(&dir.0)?.ok_or("busy")?;
    let mut state = State::default();
    state.home.bridge = Bridge::for_client(conn.client.clone())?;
    state.home.profile = Load::Ready(Profile {
        environments: vec![env.into()],
        ..Profile::default()
    });
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    wait(&mut rt);
    rt.state.home.bridge.profile_dir = Some(dir.0.clone());

    let kind = HostKind {
        extension: "docker".parse()?,
        kind: "container".parse()?,
        title: "Docker container".into(),
        offered_by: "Docker".into(),
    };
    rt.update(|s, tx| s.home.choose_machine(kind, tx));
    rt.frame(0.01);
    assert!(rt.find("machine-form").is_some());
    assert!(rt.find(CREATE_WORKSPACE).is_none());
    rt.update(|s, _| {
        if let Place::Machine(form) = &mut s.home.folder.place {
            form.show(vec![
                choice("web", MachineState::Running),
                choice("db", MachineState::Running),
                choice("old", MachineState::Stopped),
            ]);
        }
    });
    rt.frame(0.01);
    press(&mut rt, "machine-db");
    press(&mut rt, "machine-web");
    press(&mut rt, CREATE_WORKSPACE);
    until(&mut rt, "the workspace", |rt| {
        rt.state
            .home
            .environment()
            .is_some_and(|env| env.name == "web")
    });
    assert!(rt.state.home.menu == Menu::Closed);
    until(&mut rt, "the reason", |rt| rt.find("Reconnect").is_some());
    let env = rt.state.home.environment().ok_or("no workspace")?;
    assert!(matches!(
        rt.state.home.bridge.ssh_state(env),
        Some(krad_protocol::HostState::Failed { reason }) if NOT_INSTALLED.ends_with(reason)
    ));
    assert!(rt.find(ADD).is_none(), "a project needs the machine");
    drop(rt);
    drop(conn);
    let (layout, _) = crate::runtime::profile::read_layout(&dir.0)?;
    let created = layout.state.environments.get(1).ok_or("not saved")?;
    assert_eq!(
        created.host.machine(),
        Some(&choice("web", MachineState::Running).machine)
    );
    assert_eq!(created.title.as_deref(), Some("web"));
    assert_eq!(created.groups, []);
    Ok(())
}

#[test]
fn a_project_of_a_machine_is_typed_without_browsing_this_computer() {
    rune::ensure_el_hooks();
    let mut state = State::default();
    state.home.menu = Menu::Folder;
    state.home.folder.place = Place::Connected(Host::Extension {
        machine: choice("web", MachineState::Running).machine,
    });
    let mut rt = Runtime::new(
        state,
        |s: &State, _| form(&s.home),
        WINDOW,
        Env::new(true, 1.),
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    assert!(rt.find(PATH).is_some());
    assert!(rt.find(BROWSE).is_none());
}
