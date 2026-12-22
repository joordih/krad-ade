use super::adapter::Watch;
use super::*;
use crate::test_support::press;
use krad_client::InProcess;
use krad_domain::{
    AgentPreset, EnvironmentData, EnvironmentName, RuntimeState, VariantRunId, VariantSpec,
    VariantStatus, VariantWorktree, VariantsOrder,
};
use krad_runtime::{EnvironmentsSetup, Runtime as Engine, RuntimeSetup};
use krad_store::{open_layout_in, LayoutFile};
use rune::{Env, Runtime};
use std::{
    cell::RefCell,
    error::Error,
    path::{Path, PathBuf},
    process::Command as Process,
    time::{Duration, Instant, SystemTime},
};

const NAME: &str = "variants";
const TRACKED: &str = "notes.txt";
const FIRST_TEXT: &str = "first\n";
const WINNER_TEXT: &str = "the winner's fix\n";
const LOSER_TEXT: &str = "a discarded attempt\n";
const STRAY_TEXT: &str = "uncommitted base edit\n";
const ATTEMPTS: u32 = 4;
const WINNER: VariantId = VariantId(2);
const WAIT: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(20);
const WIDTH: f32 = 1440.;
const HEIGHT: f32 = 720.;
const GIT_IDENTITY: [&str; 6] = [
    "-c",
    "user.name=Krad Test",
    "-c",
    "user.email=krad@test.invalid",
    "-c",
    "commit.gpgsign=false",
];

type TestResult = Result<(), Box<dyn Error>>;

thread_local! {
    static SHOWN: RefCell<Option<Environment>> = const { RefCell::new(None) };
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

impl Scratch {
    fn new(name: &str) -> Result<Self, Box<dyn Error>> {
        let root =
            std::env::temp_dir().join(format!("krad-rune-variants-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&root));
        std::fs::create_dir_all(&root)?;
        Ok(Self(root.canonicalize()?))
    }

    fn base(&self) -> PathBuf {
        self.0.join("base")
    }

    fn profile(&self) -> PathBuf {
        self.0.join("profile")
    }

    fn worktree(&self, id: u32) -> PathBuf {
        self.0.join("base.worktrees").join(branch(id))
    }
}

fn branch(id: u32) -> String {
    format!("variants-1-{id}")
}

fn git(dir: &Path, args: &[&str]) -> TestResult {
    let status = Process::new("git")
        .args(GIT_IDENTITY)
        .arg("-C")
        .arg(dir)
        .args(args)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("git {args:?} failed").into())
    }
}

fn read(path: &Path) -> Result<String, Box<dyn Error>> {
    Ok(std::fs::read_to_string(path)?)
}

fn repository(scratch: &Scratch) -> Result<EnvironmentData, Box<dyn Error>> {
    let base = scratch.base();
    std::fs::create_dir_all(&base)?;
    std::fs::write(base.join(TRACKED), FIRST_TEXT)?;
    git(&base, &["init", "--quiet", "--initial-branch", "main"])?;
    git(&base, &["add", "--all"])?;
    git(&base, &["commit", "--quiet", "--message", "first"])?;

    let mut data = EnvironmentData::empty(EnvironmentName::new(NAME.to_owned()));
    let group = data.add_group(base.clone(), None);
    let spec = VariantSpec::new(AgentPreset::ClaudeCode, None, None);
    let count = usize::try_from(ATTEMPTS)?;
    let order = VariantsOrder::new("Fix the login", vec![spec; count], None)?;
    let id = data
        .variant_runs
        .start(group, base.clone(), order, SystemTime::now())?;
    for attempt in 1..=ATTEMPTS {
        let path = scratch.worktree(attempt);
        let name = branch(attempt);
        let path_text = path.to_string_lossy().into_owned();
        git(
            &base,
            &["worktree", "add", "--quiet", "-b", &name, &path_text],
        )?;
        let text = if VariantId(attempt) == WINNER {
            WINNER_TEXT
        } else {
            LOSER_TEXT
        };
        std::fs::write(path.join(TRACKED), text)?;
        let group = data.add_group(path.clone(), None);
        let variant = data
            .variant_runs
            .run_mut(id)
            .and_then(|run| run.variant_mut(VariantId(attempt)))
            .ok_or("the run lost a variant")?;
        variant.status = VariantStatus::Finished;
        variant.worktree = Some(VariantWorktree {
            path,
            branch: name,
            group,
        });
    }
    Ok(data)
}

struct Flow {
    client: InProcess,
    watch: Watch,
    rt: Runtime<State>,
    profile: PathBuf,
}

impl Flow {
    fn start(state: RuntimeState, profile: &Path) -> Result<Self, Box<dyn Error>> {
        Self::with_settings(state, profile, krad_runtime::SettingsSetup::default())
    }

    fn with_settings(
        state: RuntimeState,
        profile: &Path,
        settings: krad_runtime::SettingsSetup,
    ) -> Result<Self, Box<dyn Error>> {
        let shown = state
            .environments
            .first()
            .cloned()
            .ok_or("no environment to show")?;
        SHOWN.with_borrow_mut(|kept| *kept = Some(Environment::from(shown)));
        let client = InProcess::new(Engine::start(RuntimeSetup {
            settings,
            save_after_client_edits: true,
            environments: EnvironmentsSetup {
                state,
                file: Some(LayoutFile::State.path_in(profile)),
            },
            ..RuntimeSetup::default()
        })?);
        let watch = adapter::watch(&client);
        let mut rt = Runtime::new(
            State::default(),
            |s: &State, cx: &mut rune::Cx<State>| {
                let width = cx.window_size().0;
                SHOWN.with_borrow(|env| {
                    env.as_ref().map_or_else(el, |env| {
                        row().w_full().h_full().child(view(
                            &s.home.variants,
                            &s.home.bridge,
                            env,
                            width,
                        ))
                    })
                })
            },
            (WIDTH, HEIGHT),
            Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.set_strict_keys(true);
        rt.frame(0.);
        let mut flow = Self {
            client,
            watch,
            rt,
            profile: profile.to_path_buf(),
        };
        flow.until(|model| model.blocked(NAME).is_none())?;
        Ok(flow)
    }

    fn model(&self) -> &Model {
        &self.rt.state.home.variants
    }

    fn step(&mut self) -> TestResult {
        let now = Instant::now();
        if let Some(query) = self.rt.state.home.variants.take_task_query() {
            self.watch.tasks(&self.client, query);
        }
        if let Some(request) = self.rt.state.home.variants.take_request() {
            let answer = adapter::run(&self.client, request);
            self.rt.state.home.variants.apply(answer, now);
        }
        for update in self.watch.poll()? {
            self.rt.state.home.variants.apply(update, now);
        }
        self.rt.invalidate();
        self.rt.frame(0.);
        Ok(())
    }

    fn until(&mut self, done: impl Fn(&Model) -> bool) -> TestResult {
        let deadline = Instant::now() + WAIT;
        loop {
            self.step()?;
            if done(self.model()) {
                return Ok(());
            }
            if Instant::now() > deadline {
                return Err("the variants view never reached the awaited state".into());
            }
            std::thread::sleep(POLL);
        }
    }

    fn mirrored(&self) -> Option<&VariantRun> {
        self.model()
            .mirror(NAME)
            .and_then(|mirror| mirror.runs.run(VariantRunId(1)))
    }

    fn saved(&self) -> Result<EnvironmentData, Box<dyn Error>> {
        self.client
            .handle()
            .settle()
            .wait_timeout(WAIT)
            .map_err(|error| error.to_string())?;
        let deadline = Instant::now() + WAIT;
        loop {
            let decided = open_layout_in(&self.profile)
                .layout
                .state
                .environments
                .into_iter()
                .find(|env| env.name.as_str() == NAME)
                .filter(|env| {
                    env.variant_runs
                        .run(VariantRunId(1))
                        .is_some_and(|run| run.decision.is_some())
                });
            if let Some(env) = decided {
                return Ok(env);
            }
            if Instant::now() > deadline {
                return Err("the decision never reached the state file".into());
            }
            std::thread::sleep(POLL);
        }
    }
}

fn begin(scratch: &Scratch) -> Result<Flow, Box<dyn Error>> {
    let data = repository(scratch)?;
    std::fs::create_dir_all(scratch.profile())?;
    Flow::start(
        RuntimeState {
            environments: vec![data],
            ..RuntimeState::default()
        },
        &scratch.profile(),
    )
}

#[test]
fn cancelling_a_staged_winner_sends_nothing_and_only_a_merge_offers_undo() -> TestResult {
    let scratch = Scratch::new("cancel")?;
    let mut flow = begin(&scratch)?;
    press(&mut flow.rt, "keep-B");
    assert!(flow.rt.find("confirm-pick").is_some());
    assert!(flow.rt.find("undo").is_none());
    press(&mut flow.rt, "cancel-pick");
    flow.step()?;
    assert_eq!(flow.model().staged, None);
    assert!(flow.model().busy.is_none());
    assert!(flow.mirrored().is_some_and(|run| run.decision.is_none()));
    assert_eq!(read(&scratch.base().join(TRACKED))?, FIRST_TEXT);
    flow.client
        .handle()
        .settle()
        .wait_timeout(WAIT)
        .map_err(|error| error.to_string())?;
    assert!(!LayoutFile::State.path_in(&scratch.profile()).exists());

    press(&mut flow.rt, "keep-B");
    press(&mut flow.rt, "confirm-pick");
    flow.until(|model| model.notice.is_some())?;
    assert!(flow.rt.find("toast-picked").is_some());
    assert!(flow.rt.find("undo").is_some());
    assert!(flow.rt.find("cancel-pick").is_none());
    Ok(())
}

#[test]
fn the_confirmed_winner_lands_in_the_base_and_survives_a_restart() -> TestResult {
    let scratch = Scratch::new("winner")?;
    let mut flow = begin(&scratch)?;
    press(&mut flow.rt, "keep-B");
    press(&mut flow.rt, "confirm-pick");
    assert!(flow.rt.find("toast-busy").is_some());
    flow.until(|model| model.notice.is_some())?;
    assert_eq!(
        flow.model().notice,
        Some(Notice::Picked {
            environment: NAME.to_owned(),
            run: VariantRunId(1),
        })
    );
    let decision = flow
        .mirrored()
        .and_then(|run| run.decision)
        .ok_or("the view never saw the decision")?;
    assert_eq!(decision.winner, WINNER);
    assert_eq!(read(&scratch.base().join(TRACKED))?, WINNER_TEXT);

    press(&mut flow.rt, "cleanup");
    press(&mut flow.rt, "confirm-cleanup");
    flow.until(|m| m.busy.is_none())?;
    let saved = flow.saved()?;
    let run = saved
        .variant_runs
        .run(VariantRunId(1))
        .ok_or("the saved run is gone")?;
    assert_eq!(run.decision.map(|d| d.winner), Some(WINNER));
    assert_eq!(
        run.variant(WINNER).map(|v| v.status.clone()),
        Some(VariantStatus::Chosen)
    );
    assert!(run
        .variants
        .iter()
        .filter(|v| v.id != WINNER)
        .all(|v| v.status == VariantStatus::Discarded));
    let roots: Vec<_> = saved
        .groups
        .iter()
        .map(|group| group.root.clone())
        .collect();
    assert_eq!(roots, vec![scratch.base()]);
    assert_eq!(read(&scratch.worktree(1).join(TRACKED))?, LOSER_TEXT);
    assert!(flow.rt.find("clear-selection").is_none());
    drop(flow);

    let reopened = open_layout_in(&scratch.profile()).layout.state;
    let mut flow = Flow::start(reopened, &scratch.profile())?;
    flow.until(|model| model.mirror(NAME).is_some())?;
    assert_eq!(
        flow.mirrored()
            .and_then(|run| run.decision)
            .map(|d| d.winner),
        Some(WINNER)
    );
    assert!(flow.rt.find("keep-A").is_none());
    assert!(flow.rt.find("undo").is_none());
    assert_eq!(read(&scratch.base().join(TRACKED))?, WINNER_TEXT);
    Ok(())
}

#[test]
fn a_merge_the_base_refuses_is_reported_and_leaves_the_run_open() -> TestResult {
    let scratch = Scratch::new("refused")?;
    let mut flow = begin(&scratch)?;
    std::fs::write(scratch.base().join(TRACKED), STRAY_TEXT)?;
    press(&mut flow.rt, "keep-B");
    press(&mut flow.rt, "confirm-pick");
    flow.until(|model| model.busy.is_none())?;
    assert!(matches!(flow.model().notice, Some(Notice::Failed(_))));
    assert!(flow.rt.find("toast-failed").is_some());
    flow.client
        .handle()
        .settle()
        .wait_timeout(WAIT)
        .map_err(|error| error.to_string())?;
    assert!(!LayoutFile::State.path_in(&scratch.profile()).exists());
    assert!(flow.mirrored().is_some_and(|run| run.decision.is_none()));
    assert_eq!(read(&scratch.base().join(TRACKED))?, STRAY_TEXT);
    assert_eq!(read(&scratch.worktree(2).join(TRACKED))?, WINNER_TEXT);
    assert_eq!(flow.model().staged, None);
    Ok(())
}

#[cfg(unix)]
mod checks;
mod comparison;
mod detached;
mod undo;
