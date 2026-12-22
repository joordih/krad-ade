#[cfg(unix)]
mod run_now;

use super::*;
use crate::features::kraddies::Model;
use krad_domain::{
    AgentPreset, Automation, AutomationId, AutomationKey, DigestBook, Host, Kraddie,
    KraddieCompass, KraddieWorkspace, MemoryLine, MemoryOwner, Switch, Trigger,
};
use krad_runtime::{Runtime, RuntimeSetup};
use std::path::PathBuf;
use std::time::Instant;

const SETTLE: Duration = Duration::from_secs(3);
const POLL_PAUSE: Duration = Duration::from_millis(5);
type TestResult = Result<(), Box<dyn std::error::Error>>;

fn client() -> Result<InProcess, Box<dyn std::error::Error>> {
    Ok(InProcess::new(Runtime::start(RuntimeSetup::default())?))
}

fn loaded_until(
    client: &InProcess,
    watch: &mut Watch,
    done: impl Fn(&KraddiesSnapshot) -> bool,
) -> Result<KraddiesSnapshot, Box<dyn std::error::Error>> {
    client.handle().settle().wait_timeout(SETTLE)?;
    let deadline = Instant::now() + SETTLE;
    while Instant::now() < deadline {
        for update in watch.poll()? {
            if let Update::Loaded(snapshot) = update {
                if done(&snapshot) {
                    return Ok(*snapshot);
                }
            }
        }
        std::thread::sleep(POLL_PAUSE);
    }
    Err("the runtime never reported the expected Kraddies".into())
}

fn kraddie(name: &str) -> Result<Kraddie, Box<dyn std::error::Error>> {
    Ok(Kraddie::new(name.parse()?, AgentPreset::ClaudeCode))
}

fn manual(name: &str) -> Result<Automation, Box<dyn std::error::Error>> {
    let mut automation = Automation::new(AutomationId::FIRST, name.parse()?);
    automation.triggers.push(Trigger::Manual);
    Ok(automation)
}

fn save(kraddie: Kraddie, replaced: Option<KraddieId>) -> Action {
    Action::SaveKraddie {
        kraddie: Box::new(kraddie),
        replaced,
    }
}

fn state<'a>(snapshot: &'a KraddiesSnapshot, name: &str) -> Option<&'a KraddieState> {
    snapshot
        .kraddies
        .iter()
        .find(|state| state.kraddie.name.as_str() == name)
}

#[test]
fn saving_a_kraddie_and_its_automation_is_heard_back() -> TestResult {
    let client = client()?;
    let mut watch = watch(&client);
    let bolt = kraddie("Bolt")?;
    let id = bolt.id();
    assert_eq!(run(&client, save(bolt, None)), None);
    loaded_until(&client, &mut watch, |s| state(s, "Bolt").is_some())?;

    let create = Action::CreateAutomation {
        kraddie: id.clone(),
        automation: Box::new(manual("Deps audit")?),
    };
    assert_eq!(run(&client, create), None);
    let key = AutomationKey::new(id, AutomationId::FIRST);
    let switch = Action::SwitchAutomation {
        automation: key,
        switch: Switch::Off,
    };
    assert_eq!(run(&client, switch), None);
    let heard = loaded_until(&client, &mut watch, |s| {
        state(s, "Bolt").is_some_and(|bolt| {
            bolt.automations
                .iter()
                .any(|item| item.automation.switch == Switch::Off)
        })
    })?;
    let bolt = state(&heard, "Bolt").ok_or("Bolt missing")?;
    assert_eq!(bolt.automations[0].automation.name.as_str(), "Deps audit");
    Ok(())
}

#[test]
fn a_studio_rename_replaces_the_original_and_keeps_its_compass() -> TestResult {
    let client = client()?;
    let mut watch = watch(&client);
    let bolt = kraddie("Bolt")?;
    let old = bolt.id();
    run(&client, save(bolt.clone(), None));
    let compass = KraddieCompass::try_from("# Compass\n\nShip small.".to_owned())?;
    let set = Action::SaveCompass {
        kraddie: old.clone(),
        compass: compass.clone(),
    };
    assert_eq!(run(&client, set), None);

    let mut renamed = bolt;
    renamed.name = "Volt".parse()?;
    assert_eq!(run(&client, save(renamed, Some(old))), None);
    let heard = loaded_until(&client, &mut watch, |s| {
        state(s, "Volt").is_some() && state(s, "Bolt").is_none()
    })?;
    let volt = state(&heard, "Volt").ok_or("Volt missing")?;
    assert_eq!(volt.mind.compass, compass);
    Ok(())
}

#[test]
fn saving_a_new_kraddie_under_a_taken_name_is_refused() -> TestResult {
    let client = client()?;
    run(&client, save(kraddie("Bolt")?, None));
    let again = save(kraddie("Bolt")?, None);
    assert!(matches!(
        run(&client, again.clone()),
        Some(Update::Refused { action, .. }) if action == again
    ));
    Ok(())
}

#[test]
fn forgetting_a_keepsake_removes_it_from_the_mind() -> TestResult {
    let client = client()?;
    let mut watch = watch(&client);
    let bolt = kraddie("Bolt")?;
    let id = bolt.id();
    run(&client, save(bolt, None));
    send(
        &client,
        KraddieCommand::Remember {
            kraddie: id.clone(),
            text: "Keep dependencies minimal".to_owned(),
        },
    )?;
    loaded_until(&client, &mut watch, |s| {
        state(s, "Bolt").is_some_and(|bolt| !bolt.mind.memory.lines().is_empty())
    })?;
    let forget = Action::ForgetMemory {
        kraddie: id,
        line: MemoryLine {
            index: 0,
            text: "Keep dependencies minimal".to_owned(),
        },
    };
    assert_eq!(run(&client, forget), None);
    loaded_until(&client, &mut watch, |s| {
        state(s, "Bolt").is_some_and(|bolt| bolt.mind.memory.lines().is_empty())
    })?;
    Ok(())
}

#[test]
fn runs_without_an_automation_are_refused_before_anything_starts() -> TestResult {
    let client = client()?;
    let bolt = kraddie("Bolt")?;
    let id = bolt.id();
    run(&client, save(bolt, None));
    for action in [
        Action::RunRounds(id.clone()),
        Action::RunAutomation(AutomationKey::new(id, AutomationId::FIRST)),
    ] {
        assert!(matches!(
            run(&client, action.clone()),
            Some(Update::Refused { action: refused, .. }) if refused == action
        ));
    }
    Ok(())
}

#[test]
fn opening_a_chat_needs_a_saved_kraddie_and_a_workspace() -> TestResult {
    let client = client()?;
    let bolt = kraddie("Bolt")?;
    let id = bolt.id();
    let unknown = run(&client, Action::OpenChat(id.clone()));
    assert_eq!(
        unknown,
        Some(Update::Refused {
            action: Action::OpenChat(id.clone()),
            message: NO_KRADDIE.to_owned(),
        })
    );
    run(&client, save(bolt, None));
    assert_eq!(
        run(&client, Action::OpenChat(id.clone())),
        Some(Update::Refused {
            action: Action::OpenChat(id),
            message: NO_WORKSPACE.to_owned(),
        })
    );
    Ok(())
}

#[test]
fn a_chat_opens_in_its_own_workspace_then_a_local_one_then_any() -> TestResult {
    let named = |name: &str| EnvironmentData::empty(EnvironmentName::new(name.to_owned()));
    let mut remote = named("remote");
    remote.host = Host::Ssh {
        destination: "example.invalid".parse()?,
    };
    let local = named("local");
    let mut owner = KraddieState::new(kraddie("Bolt")?);
    assert_eq!(
        chat_environment(&owner, &[remote.clone(), local.clone()]),
        Some(local.name.clone())
    );
    assert_eq!(
        chat_environment(&owner, std::slice::from_ref(&remote)),
        Some(remote.name.clone())
    );
    owner.kraddie.workspace = Some(KraddieWorkspace {
        environment: remote.name.clone(),
        repo: PathBuf::from("repo"),
    });
    assert_eq!(
        chat_environment(&owner, &[local.clone(), remote.clone()]),
        Some(remote.name)
    );
    assert_eq!(
        chat_environment(&owner, std::slice::from_ref(&local)),
        Some(local.name)
    );
    assert_eq!(chat_environment(&owner, &[]), None);
    Ok(())
}

#[test]
fn folding_replaces_changed_kraddies_and_digest_books() -> TestResult {
    let mut kraddies = KraddiesSnapshot::default();
    let bolt = KraddieState::new(kraddie("Bolt")?);
    let id = bolt.id();
    assert!(matches!(
        fold(
            &mut kraddies,
            EventKind::KraddieChanged {
                kraddie: Box::new(bolt.clone())
            }
        ),
        Folded::Changed
    ));
    fold(
        &mut kraddies,
        EventKind::KraddieChanged {
            kraddie: Box::new(bolt),
        },
    );
    assert_eq!(kraddies.kraddies.len(), 1);
    let owner = MemoryOwner::Kraddie(id.clone());
    for _ in 0..2 {
        fold(
            &mut kraddies,
            EventKind::DigestsChanged(OwnedDigests {
                owner: owner.clone(),
                book: DigestBook::default(),
            }),
        );
    }
    assert_eq!(kraddies.digests.len(), 1);
    fold(&mut kraddies, EventKind::KraddieRemoved { kraddie: id });
    assert_eq!(kraddies.kraddies, Vec::new());
    assert!(matches!(
        fold(
            &mut kraddies,
            EventKind::KraddieNotSaved {
                error: "disk full".to_owned()
            }
        ),
        Folded::Failed(message) if message == "disk full"
    ));
    Ok(())
}

#[test]
fn a_refusal_rolls_back_the_optimistic_state_and_leaves_a_notice() -> TestResult {
    let mut model = Model::default();
    let key = AutomationKey::new(kraddie("Bolt")?.id(), AutomationId::FIRST);
    model.toggle_automation(key.clone(), Switch::On);
    model.run_automation(key.clone());
    assert_eq!(model.switch_for(&key, Switch::On), Switch::Off);
    let toggled = model.take_action().ok_or("missing switch")?;
    model.apply(Update::Refused {
        action: toggled,
        message: "no such automation".to_owned(),
    });
    assert_eq!(model.switch_for(&key, Switch::On), Switch::On);
    assert_eq!(model.notice.as_deref(), Some("no such automation"));

    model.refuse_all("Profile in use · Read only");
    assert!(model.running.is_empty());
    assert_eq!(model.take_action(), None);
    assert_eq!(model.notice.as_deref(), Some("Profile in use · Read only"));
    Ok(())
}

#[test]
fn disconnected_bridge_rolls_back_an_optimistic_switch() -> TestResult {
    let mut bridge = crate::runtime::bridge::Bridge::default();
    let mut model = Model::default();
    let key = AutomationKey::new(kraddie("Bolt")?.id(), AutomationId::FIRST);
    let initial = Switch::On;
    model.toggle_automation(key.clone(), initial);
    assert_eq!(model.switch_for(&key, initial), initial.toggled());
    assert!(bridge.poll_companions(&mut model, true).0);
    assert_eq!(model.switch_for(&key, initial), initial);
    assert!(model.take_action().is_none());
    assert!(!bridge.poll_companions(&mut model, true).0);
    Ok(())
}

#[test]
fn an_empty_runtime_keeps_saved_profiles_and_round_trips_a_temporary_studio_save() -> TestResult {
    let env = EnvironmentData::empty(EnvironmentName::new("local".into()));
    let mut bridge = crate::runtime::bridge::Bridge::for_project(env)?;
    let mut chat = crate::features::chat::Model::default();
    let mut model = Model::default();
    let deadline = Instant::now() + SETTLE;
    while !bridge.connected() {
        if Instant::now() >= deadline {
            return Err("No runtime".into());
        }
        bridge.poll(&mut chat, None, true);
        std::thread::sleep(POLL_PAUSE);
    }
    let bolt = kraddie("Bolt")?;
    model.queue(save(bolt.clone(), None));
    bridge.poll_companions(&mut model, true);
    assert!(!model.has_snapshot());
    assert!(model.notice.is_some());
    model.dismiss_notice();
    model.queue(save(bolt.clone(), None));
    bridge.poll_companions(&mut model, false);
    loop {
        bridge.poll(&mut chat, None, true);
        bridge.poll_companions(&mut model, false);
        if model
            .live
            .as_ref()
            .is_some_and(|records| records.iter().any(|r| r.person.id() == bolt.id()))
        {
            break;
        }
        if Instant::now() >= deadline {
            return Err("No Studio update".into());
        }
        std::thread::sleep(POLL_PAUSE);
    }
    assert!(model.notice.is_none());
    Ok(())
}
