use super::Folder;
use crate::{
    features::editor::{self as live_editor, LanguageSetup},
    test_support::press,
    State, WINDOW,
};
use krad_domain::{ProblemSeverity, Settings};
use rune::{Env, Runtime};
use std::{
    error::Error,
    fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};

const FILE: &str = "sample.cpp";
const SOURCE: &str = "int main() {\n  return 0 }\n";
const FIXED: &str = "int main() {\n  return 0; }\n";
const TIMEOUT: Duration = Duration::from_secs(12);
const INTERVAL: Duration = Duration::from_millis(20);

fn wait_for(
    rt: &mut Runtime<State>,
    root: &Path,
    done: impl Fn(&Runtime<State>) -> bool,
) -> Result<(), Box<dyn Error>> {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        rt.update(|s, tx| {
            let home = &mut s.home;
            home.drafts.poll(tx, |_, _| {});
            home.editor.poll(root, tx);
            home.editor.finish_fix(&mut home.drafts);
        });
        rt.frame(INTERVAL.as_secs_f64());
        if done(rt) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            let editor = &rt.state.home.editor;
            return Err(format!(
                "Timed out waiting for clangd. Problems {:?}, fixes {:?}",
                editor.problems,
                editor.language.fixing().map(|f| &f.state)
            )
            .into());
        }
        thread::sleep(INTERVAL);
    }
}

#[test]
#[ignore = "requires an installed clangd with C++ quick fixes on PATH"]
fn installed_clangd_checks_a_draft_and_offers_the_missing_semicolon() -> Result<(), Box<dyn Error>>
{
    let folder = Folder::create()?;
    let root = folder.0.canonicalize()?;
    let file = root.join(FILE);
    fs::write(&file, SOURCE)?;
    let settings = Settings::default();
    let mut state = State::default();
    let home = &mut state.home;
    home.drafts
        .scope(Some(("local".into(), root.clone())), true);
    home.editor
        .open_project_file(&root, FILE.into(), &home.drafts);
    home.editor.use_language(Some(LanguageSetup {
        timeout: settings.host_timeouts.command.duration(),
        project: ("local".into(), root.clone()),
        link: krad_host::HostLink::Local,
        config_dir: root.join("config"),
        extensions: Vec::new(),
        java_engine: settings.java_engine,
        server_runtimes: settings.server_runtimes,
    }));
    home.drafts.bind_editor(Some(home.editor.draft_sink()));
    let mut rt = Runtime::new(
        state,
        |s, _| live_editor::view(&s.home.editor, &s.home.drafts),
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    press(&mut rt, "editor-util-problems");
    wait_for(&mut rt, &root, |rt| {
        rt.find("editor-problem-fix-0").is_some()
    })?;
    let problem = &rt.state.home.editor.problems[0];
    assert_eq!(problem.severity, ProblemSeverity::Error);
    assert_eq!(problem.line, Some(2));
    assert_eq!(problem.path.as_deref(), Some(Path::new(FILE)));
    press(&mut rt, "editor-problem-fix-0");
    wait_for(&mut rt, &root, |rt| rt.find("editor-quick-fix-0").is_some())?;
    let editor = &rt.state.home.editor;
    let fix = editor.language.chosen_fix(0).map_err(|e| e.to_string())?;
    assert_eq!(fix.apply(SOURCE).map_err(|e| e.to_string())?, FIXED);
    press(&mut rt, "editor-quick-fix-close");
    press(&mut rt, "editor-util-terminal");
    wait_for(&mut rt, &root, |rt| rt.find("editor-lens-fix-1").is_some())?;
    press(&mut rt, "editor-lens-fix-1");
    wait_for(&mut rt, &root, |rt| rt.find("editor-quick-fix-0").is_some())?;
    press(&mut rt, "editor-quick-fix-0");
    wait_for(&mut rt, &root, |rt| {
        rt.find("source-sample.cpp").is_some() && rt.state.home.editor.problems.is_empty()
    })?;
    let (draft, _) = rt
        .state
        .home
        .drafts
        .cursor(Path::new(FILE))
        .ok_or("missing draft")?;
    assert_eq!(draft.text, FIXED);
    assert_eq!(fs::read_to_string(file)?, SOURCE);
    rt.update(|s, _| {
        s.home.editor.use_language(None);
        s.home.drafts.bind_editor(None);
    });
    let servers = &rt.state.home.editor.language;
    assert!(servers.slots.is_empty());
    assert!(servers.documents.is_empty());
    Ok(())
}
