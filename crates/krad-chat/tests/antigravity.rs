use krad_chat::{antigravity_conversations_in, antigravity_models, harness_health, Runner};
use krad_domain::{AgentPreset, HarnessHealth, SignIn};
use krad_host::HostLink;
use std::path::PathBuf;

const PROGRAM: &str = "agy";
const MODEL: &str = "gemini-3.8-flash-low";
const EXTENSIONS: [&str; 3] = ["", ".exe", ".cmd"];
const HOME_VARS: [&str; 2] = ["HOME", "USERPROFILE"];

fn find(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .flat_map(|dir| EXTENSIONS.map(|extension| dir.join(format!("{program}{extension}"))))
        .find(|candidate| candidate.is_file())
}

#[test]
#[ignore = "runs the real agy CLI"]
fn a_live_antigravity_lists_its_models() {
    let Some(program) = find(PROGRAM) else {
        unreachable!("{PROGRAM} must be on PATH to run this test");
    };
    let models = antigravity_models(&Runner::Native(program), &std::env::temp_dir());
    let Ok(models) = models else {
        unreachable!("agy lists its models");
    };
    assert!(
        models
            .iter()
            .any(|model| model.answers_to(MODEL) && !model.efforts.is_empty()),
        "{models:?}"
    );
}

#[test]
#[ignore = "runs the real agy CLI"]
fn a_live_antigravity_reports_its_version_and_sign_in() {
    let Some(program) = find(PROGRAM) else {
        unreachable!("{PROGRAM} must be on PATH to run this test");
    };
    let health = harness_health(
        &Runner::Native(program),
        &std::env::temp_dir(),
        AgentPreset::Antigravity,
    );
    let HarnessHealth::Found {
        version: Some(_),
        sign_in,
    } = health
    else {
        unreachable!("agy reports its version: {health:?}");
    };
    assert_eq!(sign_in, SignIn::SignedIn);
}

#[test]
#[ignore = "reads the real agy conversation list"]
fn a_live_antigravity_lists_the_conversations_of_a_folder() {
    let Some(home) = HOME_VARS.iter().find_map(std::env::var_os) else {
        unreachable!("a home folder is set");
    };
    let listed = antigravity_conversations_in(
        &HostLink::Local,
        &PathBuf::from(home),
        &std::env::temp_dir(),
    );
    let Ok(listed) = listed else {
        unreachable!("agy's conversation list reads: {listed:?}");
    };
    assert!(
        !listed.is_empty(),
        "earlier agy runs leave conversations in the temp folder"
    );
}

mod fake_agy {
    use krad_chat::{read_antigravity_usage, Runner};
    use krad_domain::{PlanUsage, QuotaHold, ResetTime, WindowSpan};
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;
    use std::time::{Duration, SystemTime};

    const EXHAUSTED_REPLY: &str = include_str!("fixtures/agy-usage-exhausted.json");
    const FIVE_HOUR_RESET: &str = "2030-01-01T00:00:00Z";
    const RESUME_MARGIN: Duration = Duration::from_mins(1);
    const BEFORE_RESET: Duration = Duration::from_hours(1);
    const ONE_SECOND: Duration = Duration::from_secs(1);
    const REPLY_FILE: &str = "reply.json";
    #[cfg(unix)]
    const RUNNABLE_MODE: u32 = 0o755;

    fn done<T, E: std::fmt::Debug>(result: Result<T, E>, step: &str) -> T {
        result.unwrap_or_else(|error| unreachable!("{step}: {error:?}"))
    }

    #[cfg(windows)]
    fn install(folder: &Path, reply: &Path) -> PathBuf {
        let program = folder.join("agy.cmd");
        let script = format!("@type \"{}\"\r\n", reply.display());
        done(std::fs::write(&program, script), "write the fake agy");
        program
    }

    #[cfg(unix)]
    fn install(folder: &Path, reply: &Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let program = folder.join("agy");
        let script = format!("#!/bin/sh\ncat '{}'\n", reply.display());
        done(std::fs::write(&program, script), "write the fake agy");
        let mode = std::fs::Permissions::from_mode(RUNNABLE_MODE);
        done(
            std::fs::set_permissions(&program, mode),
            "make the fake agy runnable",
        );
        program
    }

    struct FakeAgy {
        folder: PathBuf,
        program: PathBuf,
    }

    static FAKE_AGY: OnceLock<FakeAgy> = OnceLock::new();

    fn installed() -> &'static FakeAgy {
        FAKE_AGY.get_or_init(|| {
            let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
                .join(format!("fake-agy-{}", std::process::id()));
            done(
                std::fs::create_dir_all(&folder),
                "create the fake agy folder",
            );
            let reply = folder.join(REPLY_FILE);
            done(
                std::fs::write(&reply, EXHAUSTED_REPLY),
                "write the agy reply",
            );
            let program = install(&folder, &reply);
            FakeAgy { folder, program }
        })
    }

    fn read_exhausted() -> PlanUsage {
        let fake = installed();
        let read = read_antigravity_usage(&Runner::Native(fake.program.clone()), &fake.folder);
        done(read, "read the usage through the fake agy")
    }

    fn five_hour_reset() -> SystemTime {
        ResetTime::parse_iso(FIVE_HOUR_RESET)
            .unwrap_or_else(|| unreachable!("the fixture reset is an ISO time"))
            .into()
    }

    #[test]
    fn an_exhausted_group_reads_from_agy_as_a_spent_five_hour_window() {
        let usage = read_exhausted();
        let window = usage
            .window(&WindowSpan::FiveHours)
            .unwrap_or_else(|| unreachable!("agy reports a five hour window"));
        assert_eq!(window.used, 100);
        assert!(window.limited);
        assert_eq!(window.resets_at, ResetTime::parse_iso(FIVE_HOUR_RESET));
        assert_eq!(usage.window(&WindowSpan::Weekly).map(|w| w.used), Some(60));
    }

    #[test]
    fn a_chat_stopped_by_an_exhausted_agy_resumes_once_the_limit_resets() {
        let usage = read_exhausted();
        let reset = five_hour_reset();
        let mut hold = QuotaHold::default();
        hold.turn_ended(true, Some(&usage), reset - BEFORE_RESET);
        let resume_at = reset + RESUME_MARGIN;
        assert_eq!(hold.resume_at(), Some(resume_at));
        assert!(!hold.take_due(Some(&usage), resume_at - ONE_SECOND));
        assert!(hold.take_due(Some(&usage), resume_at));
        assert_eq!(hold, QuotaHold::Free);
    }

    #[test]
    fn a_chat_that_ends_well_is_not_held_by_an_exhausted_agy() {
        let usage = read_exhausted();
        let mut hold = QuotaHold::default();
        hold.turn_ended(false, Some(&usage), five_hour_reset() - BEFORE_RESET);
        assert_eq!(hold.resume_at(), None);
    }
}
