use super::super::{command, fold, run, watch, Update, Watch};
use crate::features::kraddies::Action;
use crate::runtime::connection::{connect_with_shelf, Connection};
use futures::{FutureExt, StreamExt};
use krad_domain::{
    new_uuid, AgentPreset, Automation, AutomationId, AutomationKey, CatchUp, EnvironmentData,
    EnvironmentName, Kraddie, KraddieOutcome, KraddieRun, KraddieSchedule, KraddieWake,
    KraddieWorkspace, LocalMoment, Settings, TimeOfDay, Trigger, Weekdays, LAYOUT_SCHEMA_VERSION,
};
use krad_protocol::{Feed, KraddieCommand, KraddiesSnapshot, Scope};
use krad_store::{settings_file_in, KraddieShelf, LayoutFile};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as Process;
use std::time::{Duration, Instant, SystemTime};

type TestResult = Result<(), Box<dyn Error>>;

const ENVIRONMENT: &str = "main";
const KRADDIES_FOLDER: &str = "kraddies";
const REPO_FOLDER: &str = "repo";
const TRACKED: &str = "notes.txt";
const BULLETS_HARNESS: &str = "../krad-runtime/tests/fixtures/fake-harness/claude-bullets";
const GIT_IDENTITY: [&str; 4] = [
    "-c",
    "user.name=Krad Test",
    "-c",
    "user.email=krad@test.invalid",
];
const WAIT: Duration = Duration::from_secs(15);
const QUIET: Duration = Duration::from_millis(600);
const POLL: Duration = Duration::from_millis(20);
const ROUTINE: AutomationId = AutomationId(1);

struct Profile(PathBuf);

impl Profile {
    fn create() -> Result<Self, Box<dyn Error>> {
        let path = std::env::temp_dir().join(format!("krad-rune-run-now-{}", new_uuid()));
        fs::create_dir(&path)?;
        Ok(Self(path.canonicalize()?))
    }

    fn repo(&self) -> PathBuf {
        self.0.join(REPO_FOLDER)
    }

    fn connect(&self) -> Result<Connection, Box<dyn Error>> {
        let deadline = Instant::now() + WAIT;
        loop {
            if let Some(connection) = connect_with_shelf(&self.0, true)? {
                return Ok(connection);
            }
            if Instant::now() >= deadline {
                return Err("the previous runtime never released the profile".into());
            }
            std::thread::sleep(POLL);
        }
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn git(repo: &Path, args: &[&str]) -> TestResult {
    let status = Process::new("git")
        .args(GIT_IDENTITY)
        .arg("-C")
        .arg(repo)
        .args(args)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("git {args:?} failed").into())
    }
}

fn committed_repo(root: &Path) -> TestResult {
    fs::create_dir(root)?;
    fs::write(root.join(TRACKED), "first\n")?;
    git(root, &["init", "--quiet", "--initial-branch", "main"])?;
    git(root, &["config", "commit.gpgsign", "false"])?;
    git(root, &["add", "--all"])?;
    git(root, &["commit", "--quiet", "--message", "first"])
}

fn fake_claude_settings() -> Result<Settings, Box<dyn Error>> {
    let program = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(BULLETS_HARNESS)
        .canonicalize()?;
    let mut settings = Settings::default();
    settings.harness_commands.insert(
        AgentPreset::ClaudeCode,
        program.to_string_lossy().into_owned(),
    );
    Ok(settings)
}

fn daily_with_catch_up() -> Result<Automation, Box<dyn Error>> {
    let mut routine = Automation::new(ROUTINE, "Sweep".parse()?);
    routine.catch_up = CatchUp::Day;
    routine.triggers = vec![
        Trigger::Manual,
        Trigger::Schedule {
            schedule: KraddieSchedule::At {
                time: TimeOfDay::new(0, 0).map_err(|_| "invalid midnight")?,
                days: Weekdays::EVERY_DAY,
            },
        },
    ];
    Ok(routine)
}

fn seed(profile: &Profile) -> Result<AutomationKey, Box<dyn Error>> {
    let repo = profile.repo();
    committed_repo(&repo)?;
    let mut data = EnvironmentData::empty(EnvironmentName::new(ENVIRONMENT.to_owned()));
    data.add_group(repo.clone(), None);
    let state = serde_json::json!({
        "version": LAYOUT_SCHEMA_VERSION,
        "environments": [serde_json::to_value(&data)?],
    });
    fs::write(
        LayoutFile::State.path_in(&profile.0),
        serde_json::to_vec(&state)?,
    )?;
    fs::write(
        settings_file_in(&profile.0),
        serde_json::to_vec(&fake_claude_settings()?)?,
    )?;
    let mut kraddie = Kraddie::new("Night Owl".parse()?, AgentPreset::ClaudeCode);
    kraddie.workspace = Some(KraddieWorkspace {
        environment: data.name,
        repo,
    });
    let routine = daily_with_catch_up()?;
    assert!(
        routine.missed_run_at(None, LocalMoment::utc(SystemTime::now())),
        "without manual_only the runtime would catch this routine up on start"
    );
    let shelf = KraddieShelf::at(profile.0.join(KRADDIES_FOLDER));
    shelf.write(&kraddie)?;
    shelf.write_automations(&kraddie.id(), &[routine])?;
    Ok(AutomationKey::new(kraddie.id(), ROUTINE))
}

fn routine_runs(snapshot: &KraddiesSnapshot, key: &AutomationKey) -> Option<Vec<KraddieRun>> {
    snapshot
        .kraddies
        .iter()
        .find(|state| state.id() == key.kraddie)?
        .automations
        .iter()
        .find(|routine| routine.automation.id == key.automation)
        .map(|routine| routine.history.newest_first().cloned().collect())
}

fn runtime_runs(
    connection: &Connection,
    key: &AutomationKey,
) -> Result<Vec<KraddieRun>, Box<dyn Error>> {
    let snapshot = connection
        .client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(WAIT)?;
    routine_runs(&snapshot.kraddies, key).ok_or_else(|| "the routine was not loaded".into())
}

fn outcomes_heard(
    watch: &mut Watch,
    key: &AutomationKey,
    outcomes: &mut Vec<KraddieOutcome>,
) -> Result<(), Box<dyn Error>> {
    while let Some(feed) = watch.feed.next().now_or_never() {
        match feed.ok_or("the runtime stopped")? {
            Feed::Snapshot(snapshot) => watch.kraddies = *snapshot.kraddies,
            Feed::Event(event) => drop(fold(&mut watch.kraddies, event.kind)),
        }
        let latest = routine_runs(&watch.kraddies, key)
            .and_then(|runs| runs.first().map(|run| run.outcome.clone()));
        if let Some(outcome) = latest.filter(|outcome| outcomes.last() != Some(outcome)) {
            outcomes.push(outcome);
        }
    }
    Ok(())
}

fn finished_run(
    watch: &mut Watch,
    key: &AutomationKey,
) -> Result<Vec<KraddieOutcome>, Box<dyn Error>> {
    let mut outcomes = Vec::new();
    let deadline = Instant::now() + WAIT;
    while Instant::now() < deadline {
        outcomes_heard(watch, key, &mut outcomes)?;
        if outcomes.last().is_some_and(|outcome| !outcome.is_live()) {
            return Ok(outcomes);
        }
        std::thread::sleep(POLL);
    }
    Err(format!("the run never settled, heard {outcomes:?}").into())
}

fn stays_idle(connection: &Connection, key: &AutomationKey) -> Result<usize, Box<dyn Error>> {
    let before = runtime_runs(connection, key)?.len();
    std::thread::sleep(QUIET);
    connection.client.handle().settle().wait_timeout(WAIT)?;
    let after = runtime_runs(connection, key)?.len();
    assert_eq!(after, before, "a run started without Run now");
    Ok(after)
}

#[test]
fn run_now_moves_through_live_states_finishes_and_its_history_survives_a_reopen() -> TestResult {
    let profile = Profile::create()?;
    let key = seed(&profile)?;

    let first = profile.connect()?;
    let mut feed = watch(&first.client);
    first.client.handle().settle().wait_timeout(WAIT)?;
    assert_eq!(stays_idle(&first, &key)?, 0);
    assert!(
        matches!(feed.poll()?.first(), Some(Update::Loaded(_))),
        "the watch never loaded the Kraddies"
    );

    let run_now = Action::RunAutomation(key.clone());
    assert_eq!(
        command(run_now.clone()),
        Some(KraddieCommand::Run {
            automation: key.clone(),
            prompt: None,
        })
    );
    assert_eq!(run(&first.client, run_now), None);
    let outcomes = finished_run(&mut feed, &key)?;
    assert!(
        outcomes.first().is_some_and(KraddieOutcome::is_live),
        "no live state before the result: {outcomes:?}"
    );
    assert_eq!(outcomes.last(), Some(&KraddieOutcome::Finished));

    let heard = runtime_runs(&first, &key)?;
    let [ran] = heard.as_slice() else {
        return Err(format!("expected one run, found {heard:?}").into());
    };
    assert_eq!(ran.wake, KraddieWake::Manual);
    assert_eq!(ran.outcome, KraddieOutcome::Finished);
    assert!(ran.session.is_some(), "the run kept no chat");
    assert_eq!(stays_idle(&first, &key)?, 1);
    drop(feed);
    drop(first);

    let reopened = profile.connect()?;
    reopened.client.handle().settle().wait_timeout(WAIT)?;
    let kept = runtime_runs(&reopened, &key)?;
    let [saved] = kept.as_slice() else {
        return Err(format!("expected the saved run after reopening, found {kept:?}").into());
    };
    assert_eq!(saved.id, ran.id);
    assert_eq!(saved.wake, KraddieWake::Manual);
    assert_eq!(saved.outcome, KraddieOutcome::Finished);
    assert_eq!(saved.session, ran.session);
    assert_eq!(stays_idle(&reopened, &key)?, 1);
    drop(reopened);
    Ok(())
}

mod rounds;
