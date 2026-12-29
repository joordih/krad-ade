use super::*;
use crate::ui::Load;
use krad_domain::ExtensionMachine;
use krad_extensions::api::protocol::MachineState;

const KIND: &str = r#"

[[contributes.host_kind]]
id = "container"
title = "Docker container"
"#;
const BOX: &str = "box";

type Channel = Result<MachineChannel, String>;

fn offering() -> String {
    format!("{MANIFEST}{KIND}").replace("activation = [\"startup\"]", "")
}

fn boxed(extension: &str, kind: &str) -> Machine {
    Machine::Extension {
        machine: ExtensionMachine {
            extension: extension.into(),
            kind: kind.into(),
            id: "0a1b".into(),
            label: "web".into(),
        },
    }
}

impl Rig {
    fn on_machine(manifest: &str, host: Machine) -> Result<Self, Box<dyn std::error::Error>> {
        let mut rig = Self::with(manifest)?;
        let mut unreached = place(BOX, host);
        unreached.is_ready = false;
        rig.world.places.push(unreached);
        Ok(rig)
    }

    fn wanted(&mut self) {
        let environment = EnvironmentName::new(BOX.into());
        self.host.change(Change::MachineWanted(environment));
    }

    fn handed(&self) -> Vec<Channel> {
        let effects = self.effects.iter();
        effects
            .filter_map(|effect| match effect {
                Effect::HandChannel {
                    environment,
                    channel,
                } if environment.as_str() == BOX => Some(channel.clone()),
                _ => None,
            })
            .collect()
    }

    fn channel(&mut self) -> Result<Channel, Box<dyn std::error::Error>> {
        self.until("the channel", |rig| !rig.handed().is_empty())?;
        let mut handed = self.handed();
        assert_eq!(handed.len(), 1);
        self.effects.clear();
        Ok(handed.remove(0))
    }

    fn refused(&mut self) -> Result<String, Box<dyn std::error::Error>> {
        match self.channel()? {
            Ok(channel) => Err(format!("not refused: {channel:?}").into()),
            Err(reason) => Ok(reason),
        }
    }
}

type Played = std::thread::JoinHandle<Result<(Fake, Value), String>>;

fn answers(mut program: Fake, method: &'static str, answer: Value) -> Played {
    std::thread::spawn(move || {
        let play = || -> Result<Value, Box<dyn std::error::Error>> {
            program.initialize()?;
            let asked = program.read_method(method)?;
            let mut message = answer;
            message["id"] = asked["id"].clone();
            program.send(message)?;
            Ok(asked["params"].clone())
        };
        let params = play().map_err(|error| error.to_string())?;
        Ok((program, params))
    })
}

#[test]
fn a_machine_waits_for_the_extensions_and_gets_the_channel_its_program_opens() -> TestResult {
    let mut rig = Rig::on_machine(&offering(), boxed("presence", "container"))?;
    rig.wanted();
    rig.wanted();
    rig.poll();
    assert_eq!(rig.handed(), []);
    assert!(!rig.host.is_idle(), "it still owes an answer");

    rig.configure(vec![rig.entry.clone()]);
    let program = rig.program()?;
    let command = json!({"program": "docker", "args": ["exec", "-i", "0a1b", "sh"],
        "env": {"DOCKER_HOST": "unix:///socket"}});
    let played = answers(
        program,
        "host/connect",
        json!({"result": {"command": command}}),
    );
    let channel = rig.channel()??;
    assert_eq!(channel.program, "docker");
    assert_eq!(channel.args, ["exec", "-i", "0a1b", "sh"]);
    assert_eq!(
        channel.env,
        [("DOCKER_HOST".to_owned(), "unix:///socket".to_owned())]
    );
    let (_program, params) = played.join().map_err(|_| "the program panicked")??;
    assert_eq!(params, json!({"kind": "container", "machine": "0a1b"}));
    Ok(())
}

#[test]
fn a_machine_says_why_its_extension_cannot_reach_it() -> TestResult {
    let mut rig = Rig::on_machine(&offering(), boxed("presence", "container"))?;
    rig.configure(Vec::new());
    rig.wanted();
    assert_eq!(
        rig.refused()?,
        "presence is not installed; add it again in Settings to reach this machine"
    );

    let trusted = rig.entry.trusted.clone();
    rig.entry.enabled = false;
    rig.configure(vec![rig.entry.clone()]);
    rig.wanted();
    assert_eq!(
        rig.refused()?,
        "presence is disabled; enable it in Settings to reach this machine"
    );

    rig.entry.enabled = true;
    rig.entry.trusted = None;
    rig.configure(vec![rig.entry.clone()]);
    rig.wanted();
    assert_eq!(
        rig.refused()?,
        "presence is not trusted; review it in Settings to reach this machine"
    );

    rig.entry.trusted = trusted;
    rig.world.places[1].host = boxed("presence", "vm");
    rig.configure(vec![rig.entry.clone()]);
    rig.wanted();
    assert_eq!(
        rig.refused()?,
        "Presence no longer offers this kind of machine"
    );
    assert_eq!(rig.phases(), [], "no reason needs the program");
    Ok(())
}

#[test]
fn a_machine_hears_that_its_program_refused_stopped_or_never_started() -> TestResult {
    let mut rig = Rig::on_machine(&offering(), boxed("presence", "container"))?;
    rig.configure(vec![rig.entry.clone()]);
    rig.wanted();
    let program = rig.program()?;
    let played = answers(
        program,
        "host/connect",
        json!({"error": {"code": -32000, "message": "no such container"}}),
    );
    let reason = rig.refused()?;
    assert!(
        reason.starts_with("Presence could not open a channel to web: ")
            && reason.contains("no such container"),
        "{reason}"
    );
    let (program, _) = played.join().map_err(|_| "the program panicked")??;

    rig.configure(Vec::new());
    rig.until("the program to stop", |rig| rig.phases().is_empty())?;
    drop(program);
    rig.configure(vec![rig.entry.clone()]);
    rig.wanted();
    let program = rig.program()?;
    rig.configure(Vec::new());
    assert_eq!(rig.refused()?, "Presence stopped before it answered");
    drop(program);

    *rig.starter.missing.lock().map_err(|e| e.to_string())? =
        Some(krad_domain::ServerRuntimeId::new("node"));
    rig.configure(vec![rig.entry.clone()]);
    rig.wanted();
    let reason = rig.refused()?;
    assert!(reason.contains("node is needed"), "{reason}");
    Ok(())
}

#[test]
fn a_program_of_each_workspace_reaches_machines_from_a_local_one() -> TestResult {
    let manifest = offering().replace("placement = \"app\"", "placement = \"environment\"");
    let mut rig = Rig::on_machine(&manifest, boxed("presence", "container"))?;
    rig.world.places.remove(0);
    rig.configure(vec![rig.entry.clone()]);
    rig.wanted();
    assert_eq!(
        rig.refused()?,
        "Presence needs an open workspace on this computer to reach this machine"
    );
    rig.world.places.push(place("main", Machine::Local));
    rig.wanted();
    let params = answers(
        rig.program()?,
        "host/connect",
        json!({"result": {"command": {"program": "docker"}}}),
    );
    assert_eq!(rig.channel()??.program, "docker");
    params.join().map_err(|_| "the program panicked")??;
    Ok(())
}

#[test]
fn a_kind_lists_its_running_machines_first() -> TestResult {
    let mut rig = Rig::with(&offering())?;
    rig.configure(vec![rig.entry.clone()]);
    rig.until("the extension to be read", |rig| {
        !rig.host.host_kinds().is_empty()
    })?;
    let kinds = rig.host.host_kinds();
    assert_eq!(kinds.len(), 1);
    assert_eq!(kinds[0].title, "Docker container");
    assert_eq!(kinds[0].offered_by, "Presence");
    assert_eq!(rig.phases(), [], "offering starts no program");

    let Load::Pending(listed) = rig.host.list_machines(&kinds[0]) else {
        return Err("the machines were not asked for".into());
    };
    let machine = |id, label, state| json!({"id": id, "label": label, "state": state});
    let played = answers(
        rig.program()?,
        "host/list",
        json!({"result": [
            machine("1", "api", "stopped"),
            machine("2", "web", "running"),
            machine("3", "db", "running"),
        ]}),
    );
    let deadline = Instant::now() + PATIENCE;
    let machines = loop {
        rig.poll();
        if let Ok(machines) = listed.recv_timeout(PAUSE) {
            break machines?;
        }
        assert!(Instant::now() < deadline, "the machines were never listed");
    };
    let shown: Vec<_> = machines
        .iter()
        .map(|choice| (choice.machine.label.as_str(), choice.state))
        .collect();
    assert_eq!(
        shown,
        [
            ("db", MachineState::Running),
            ("web", MachineState::Running),
            ("api", MachineState::Stopped),
        ]
    );
    assert_eq!(machines[0].machine.extension, "presence");
    assert_eq!(machines[0].machine.kind, "container");
    let (_, params) = played.join().map_err(|_| "the program panicked")??;
    assert_eq!(params, json!({"kind": "container"}));

    rig.configure(Vec::new());
    rig.until("the extension to go", |rig| {
        rig.host.host_kinds().is_empty()
    })?;
    assert!(matches!(
        rig.host.list_machines(&kinds[0]),
        Load::Failed(reason) if reason.contains("is not installed")
    ));
    Ok(())
}
