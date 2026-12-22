use super::*;
use std::os::unix::fs::PermissionsExt;

const OWN_MEMORY: &str = "Prefer short summaries";
const OTHER_MEMORY: &str = "Use long introductions";
const TURN: &str = "../krad-chat/tests/fixtures/fake-harness/claude-turn.jsonl";
const RECORDER: &str = r#"#!/bin/sh
dir=$(dirname "$0")
while IFS= read -r line; do
    case "$line" in
        *'"type":"user"'*)
            printf '%s\n' "$*" "$line" > "$dir/request"
            cat "$dir/turn"
            ;;
    esac
done
"#;

fn prepare(profile: &Profile) -> TestResult {
    let shelf = KraddieShelf::at(profile.0.join(KRADDIES_FOLDER));
    for (name, note) in [("First", OTHER_MEMORY), ("Night Owl", OWN_MEMORY)] {
        let person = Kraddie::new(name.parse()?, AgentPreset::ClaudeCode);
        shelf.write(&person)?;
        let mut memory = krad_domain::KraddieMemory::default();
        memory.add(note)?;
        shelf.write_memory(&person.id(), &memory)?;
    }
    let script = profile.0.join("rounds");
    fs::write(&script, RECORDER)?;
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700))?;
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join(TURN),
        profile.0.join("turn"),
    )?;
    let mut settings = Settings::default();
    settings.harness_commands.insert(
        AgentPreset::ClaudeCode,
        script.to_string_lossy().into_owned(),
    );
    fs::write(settings_file_in(&profile.0), serde_json::to_vec(&settings)?)?;
    Ok(())
}

#[test]
fn studio_assigns_a_project_and_rounds_never_runs_the_default_automation() -> TestResult {
    use super::super::{loaded_until, state};
    use crate::{
        features::kraddies::view, runtime::profile::read_layout, test_support::press, Page, State,
    };
    use rune::{Env, Runtime};

    let profile = Profile::create()?;
    let key = seed(&profile)?;
    prepare(&profile)?;
    let connection = profile.connect()?;
    let client = &connection.client;
    let mut feed = watch(client);
    let initial = loaded_until(client, &mut feed, |snapshot| snapshot.kraddies.len() == 2)?;
    let mut app = State::default();
    app.home.kraddies.apply_snapshot(initial);
    app.home.set_test_profile(read_layout(&profile.0)?.0.into());
    let mut rt = Runtime::new(
        app,
        |s, _| {
            let Some(layout) = s.home.profile_ready() else {
                return rune::el();
            };
            rune::row().w_full().h_full().child(view(
                &s.home.kraddies,
                layout,
                Page::Kraddie,
                1200.,
            ))
        },
        (1200., 720.),
        Env::new(true, 1.),
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    press(&mut rt, "person-Night Owl");
    press(&mut rt, "hero-studio");
    press(&mut rt, "kraddie-project-0-0");
    press(&mut rt, "studio-save");
    let save = rt
        .state
        .home
        .kraddies
        .take_action()
        .ok_or("missing Studio save")?;
    assert_eq!(run(client, save), None);
    let saved = loaded_until(client, &mut feed, |snapshot| {
        state(snapshot, "Night Owl").is_some_and(|s| s.kraddie.workspace.is_some())
    })?;
    let assigned = state(&saved, "Night Owl").ok_or("lost selected Kraddie")?;
    assert_eq!(
        assigned.kraddie.workspace.as_ref().map(|w| &w.repo),
        Some(&profile.repo())
    );
    assert!(assigned.check_ins.latest().is_none());
    assert_eq!(stays_idle(&connection, &key)?, 0);
    rt.update(move |s, _| s.home.kraddies.apply_snapshot(saved));
    rt.frame(0.);
    press(&mut rt, "hero-run-rounds");
    let action = rt
        .state
        .home
        .kraddies
        .take_action()
        .ok_or("missing Rounds request")?;
    assert_eq!(
        command(action.clone()),
        Some(KraddieCommand::RunRounds {
            kraddie: key.kraddie.clone()
        })
    );
    assert_eq!(run(client, action), None);
    let done = loaded_until(client, &mut feed, |snapshot| {
        state(snapshot, "Night Owl")
            .and_then(|s| s.check_ins.latest())
            .is_some_and(|r| !r.outcome.is_live())
    })?;
    let check = state(&done, "Night Owl")
        .and_then(|s| s.check_ins.latest())
        .ok_or("missing check-in")?;
    let request = fs::read_to_string(profile.0.join("request"))?;
    assert!(request.contains("--permission-mode plan"));
    assert!(request.contains("You are Night Owl"));
    assert!(request.contains(OWN_MEMORY));
    assert!(!request.contains(OTHER_MEMORY));
    assert_eq!(check.wake, KraddieWake::Rounds);
    assert_eq!(check.outcome, KraddieOutcome::Finished);
    assert!(state(&done, "First").is_some_and(|s| s.check_ins.latest().is_none()));
    assert_eq!(stays_idle(&connection, &key)?, 0);
    rt.update(move |s, _| s.home.kraddies.apply_snapshot(done));
    rt.frame(0.);
    assert!(rt.find("rounds-result").is_some());
    press(&mut rt, "person-First");
    assert!(rt.find("rounds-result").is_none());
    Ok(())
}

#[test]
fn a_quiet_round_works_without_automations_and_leaves_no_chat() -> TestResult {
    use super::super::{loaded_until, state};
    use crate::features::kraddies::{Model, RoundStatus};
    let profile = Profile::create()?;
    seed(&profile)?;
    prepare(&profile)?;
    let shelf = KraddieShelf::at(profile.0.join(KRADDIES_FOLDER));
    let mut first = Kraddie::new("First".parse()?, AgentPreset::ClaudeCode);
    first.workspace = Some(KraddieWorkspace {
        environment: EnvironmentName::new(ENVIRONMENT.to_owned()),
        repo: profile.repo(),
    });
    shelf.write(&first)?;
    let turn = profile.0.join("turn");
    fs::write(
        &turn,
        fs::read_to_string(&turn)?.replace("Two tabs rotate at once.", "NOTHING_TO_SUGGEST"),
    )?;
    let connection = profile.connect()?;
    let client = &connection.client;
    let mut feed = watch(client);
    let initial = loaded_until(client, &mut feed, |snapshot| snapshot.kraddies.len() == 2)?;
    let selected = state(&initial, "First").ok_or("missing First")?;
    assert!(
        selected.automations.is_empty(),
        "unexpected default automation"
    );
    assert!(selected.last_check_in.is_none());
    assert_eq!(run(client, Action::RunRounds(first.id())), None);
    let done = loaded_until(client, &mut feed, |snapshot| {
        state(snapshot, "First")
            .is_some_and(|s| s.last_check_in.is_some() && s.check_ins.latest().is_none())
    })?;
    let mut model = Model::default();
    model.apply_snapshot(done);
    assert!(matches!(
        model.rounds.get(&first.id()),
        Some(RoundStatus::Quiet)
    ));
    let snapshot = client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(WAIT)?;
    assert!(snapshot
        .environments
        .iter()
        .all(|env| env.sessions.is_empty()));
    Ok(())
}

#[test]
fn a_launch_failure_is_not_a_quiet_round() -> TestResult {
    use super::super::{loaded_until, state};
    use crate::features::kraddies::{Model, RoundStatus};
    let profile = Profile::create()?;
    let key = seed(&profile)?;
    let mut settings = Settings::default();
    settings.harness_commands.insert(
        AgentPreset::ClaudeCode,
        profile
            .0
            .join("missing-agent")
            .to_string_lossy()
            .into_owned(),
    );
    fs::write(settings_file_in(&profile.0), serde_json::to_vec(&settings)?)?;
    let connection = profile.connect()?;
    let client = &connection.client;
    let mut feed = watch(client);
    loaded_until(client, &mut feed, |snapshot| {
        state(snapshot, "Night Owl").is_some()
    })?;
    assert_eq!(run(client, Action::RunRounds(key.kraddie.clone())), None);
    let done = loaded_until(client, &mut feed, |snapshot| {
        state(snapshot, "Night Owl")
            .and_then(|s| s.check_ins.latest())
            .is_some_and(|r| !r.outcome.is_live())
    })
    .map_err(|error| {
        let latest = state(&feed.kraddies, "Night Owl").and_then(|s| s.check_ins.latest());
        let snapshot = client
            .handle()
            .snapshot(Scope::Runtime)
            .wait_timeout(WAIT)
            .ok();
        let chat = snapshot.as_ref().and_then(|s| s.chats.first()).map(|c| {
            (
                c.state.working,
                c.state.alive,
                c.state.queued.len(),
                c.state.problem.is_some(),
            )
        });
        format!(
            "{error}, check-in live: {}, chat (working, alive, queued, problem): {chat:?}",
            latest.is_some_and(|run| run.outcome.is_live())
        )
    })?;
    let snapshot = client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(WAIT)?;
    let chat = snapshot
        .chats
        .first()
        .ok_or("missing failed check-in chat")?;
    assert!(
        chat.state.queued.is_empty(),
        "failed check-in left a queued prompt"
    );
    assert!(!chat.state.working);
    let mut model = Model::default();
    model.apply_snapshot(done);
    assert!(matches!(
        model.rounds.get(&key.kraddie),
        Some(RoundStatus::Run(KraddieOutcome::Failed { .. }))
    ));
    assert_eq!(runtime_runs(&connection, &key)?.len(), 0);
    Ok(())
}
