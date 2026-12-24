use super::*;
use crate::features::palette::TestProject;
use rune::{Key, KeyEvent, Mods};
use std::error::Error;

const FILE: &str = "lib.rs";
const FIELD: &str = "source-lib.rs";
const SCROLL: &str = "draft-scroll-lib.rs";

fn step(rt: &mut Runtime<State>, root: &Path) {
    let root = root.to_owned();
    rt.update(move |s, tx| {
        let home = &mut s.home;
        home.editor.sync_documents(&mut home.drafts);
        home.drafts
            .poll(tx, |path, text| home.editor.reload_saved(path, text));
        home.editor
            .track_location(&root, None, &mut home.drafts, tx);
        home.editor.poll(&root, tx);
        home.editor
            .poll_mention(Some(krad_host::HostLink::Local), &home.drafts, tx);
    });
    rt.frame(1. / 60.);
}

fn wait_for(
    rt: &mut Runtime<State>,
    root: &Path,
    ready: impl Fn(&Runtime<State>) -> bool,
) -> Result<(), &'static str> {
    for _ in 0..400 {
        step(rt, root);
        if ready(rt) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Err("the editor did not get there")
}

fn open(
    tag: &str,
    text: &str,
    line: Option<usize>,
) -> Result<(TestProject, Runtime<State>), Box<dyn Error>> {
    let dir = TestProject::new(tag, &[FILE])?;
    fs::write(dir.0.join(FILE), text)?;
    let mut state = State::default();
    state
        .home
        .drafts
        .scope(Some(("local".into(), dir.0.clone())), true);
    let mut rt = runtime(state);
    let root = dir.0.clone();
    rt.update(|s, _| {
        let home = &mut s.home;
        home.editor
            .open_project_line(&root, FILE.into(), line, &home.drafts);
    });
    wait_for(&mut rt, &root, |rt| rt.find(FIELD).is_some())?;
    Ok((dir, rt))
}

fn send(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.);
}

fn text(rt: &Runtime<State>) -> String {
    rt.state
        .home
        .drafts
        .cursor(Path::new(FILE))
        .map_or_default(|(edit, _)| edit.text.clone())
}

fn is_draft(rt: &Runtime<State>) -> bool {
    rt.state.home.drafts.has_draft(Path::new(FILE))
}

#[test]
fn a_file_opens_ready_to_type_and_keeps_its_colours_numbers_and_minimap(
) -> Result<(), Box<dyn Error>> {
    let (dir, mut rt) = open("writing", "fn main() {}\nlet a = 1;\n", None)?;
    assert!(rt.find("Edit").is_none());
    assert!(rt.find("Save").is_none());
    assert!(!is_draft(&rt));
    for key in ["editor-line-numbers", "editor-minimap", "Find in file"] {
        assert!(rt.find(key).is_some(), "{key}");
    }
    rt.settle_all();
    rt.frame(0.1);
    let ([left, top, _, _], _) = rt.presented(FIELD).ok_or("missing field")?;
    rt.pointer_down(left + 1., top + 5.);
    rt.pointer_up(left + 1., top + 5.);
    rt.frame(0.);
    assert!(rt.find("editor-caret-line").is_some());
    send(&mut rt, Key::Text("pub ".into()));
    assert_eq!(text(&rt), "pub fn main() {}\nlet a = 1;\n");
    step(&mut rt, &dir.0);
    assert!(is_draft(&rt));
    for key in [
        "editor-line-numbers",
        "editor-minimap",
        "editor-tab-dirty-0",
        "Save",
        "Discard",
    ] {
        assert!(rt.find(key).is_some(), "{key}");
    }
    rt.settle_all();
    rt.frame(0.1);
    let ([x, y, _, _], _) = rt.presented(FIELD).ok_or("missing field")?;
    assert!(
        (x - left).abs() < 0.1 && (y - top).abs() < 0.1,
        "{x} {y} moved from {left} {top}"
    );
    send(&mut rt, Key::Tab);
    assert_eq!(text(&rt), "pub     fn main() {}\nlet a = 1;\n");
    press(&mut rt, "Discard");
    assert_eq!(text(&rt), "fn main() {}\nlet a = 1;\n");
    assert!(!is_draft(&rt));
    assert!(rt.find("Save").is_none());
    assert_eq!(fs::read_to_string(dir.0.join(FILE))?, text(&rt));
    Ok(())
}

#[test]
fn an_untouched_file_follows_the_disk_and_a_changed_one_does_not() -> Result<(), Box<dyn Error>> {
    let (dir, mut rt) = open("following", "one\n", None)?;
    let path = dir.0.join(FILE);
    fs::write(&path, "two\n")?;
    let root = dir.0.clone();
    rt.update(|s, _| s.home.editor.request_reload(&root));
    wait_for(&mut rt, &root, |rt| text(rt) == "two\n")?;
    press(&mut rt, FIELD);
    send(&mut rt, Key::Text("x".into()));
    let changed = text(&rt);
    assert_ne!(changed, "two\n");
    fs::write(&path, "three\n")?;
    rt.update(|s, _| s.home.editor.request_reload(&root));
    settle(&mut rt, &root)?;
    for _ in 0..20 {
        step(&mut rt, &root);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(text(&rt), changed);
    rt.update(|s, _| s.home.editor.close_tab(0));
    step(&mut rt, &root);
    assert!(is_draft(&rt));
    Ok(())
}

#[test]
fn closing_an_untouched_file_forgets_it() -> Result<(), Box<dyn Error>> {
    let (dir, mut rt) = open("closing", "one\n", None)?;
    rt.update(|s, _| s.home.editor.close_tab(0));
    step(&mut rt, &dir.0);
    assert!(!rt.state.home.drafts.is_open(Path::new(FILE)));
    Ok(())
}

#[test]
fn a_long_file_opens_at_its_line_and_the_minimap_scrolls_it() -> Result<(), Box<dyn Error>> {
    let body = (1..=2000)
        .map(|n| format!("let line_{n} = {n};\n"))
        .collect::<Vec<_>>()
        .concat();
    let (dir, mut rt) = open("long", &body, Some(900))?;
    for _ in 0..90 {
        step(&mut rt, &dir.0);
    }
    let line_height = rt.state.home.editor.line_height();
    let top = |rt: &Runtime<State>| -> Result<f32, &'static str> {
        let ([_, field, _, _], _) = rt.presented(FIELD).ok_or("missing field")?;
        let ([_, view, _, _], _) = rt.presented(SCROLL).ok_or("missing view")?;
        Ok((view - field) / line_height)
    };
    let at = top(&rt)?;
    assert!((850. ..900.).contains(&at), "{at}");
    let ([x, y, _, height], _) = rt.presented("editor-minimap").ok_or("missing map")?;
    rt.pointer_down(x + 20., y + 9.);
    rt.pointer_up(x + 20., y + 9.);
    for _ in 0..90 {
        rt.frame(1. / 60.);
    }
    let pressed = top(&rt)?;
    assert!(pressed < at, "{pressed}");
    rt.pointer_down(x + 20., y + height - 10.);
    rt.pointer_move(x + 20., y + height * 2.);
    rt.pointer_up(x + 20., y + height * 2.);
    for _ in 0..90 {
        rt.frame(1. / 60.);
    }
    let end = top(&rt)?;
    assert!(end > 1900., "{end}");
    Ok(())
}

#[test]
fn a_file_that_cannot_be_edited_is_still_shown() -> Result<(), Box<dyn Error>> {
    let dir = TestProject::new("mixed", &[FILE])?;
    fs::write(dir.0.join(FILE), "one\r\ntwo\nthree\r\n")?;
    let mut state = State::default();
    state
        .home
        .drafts
        .scope(Some(("local".into(), dir.0.clone())), true);
    let mut rt = runtime(state);
    let root = dir.0.clone();
    rt.update(|s, _| {
        let home = &mut s.home;
        home.editor
            .open_project_file(&root, FILE.into(), &home.drafts);
    });
    wait_for(&mut rt, &root, |rt| {
        rt.find("document-read-only").is_some() && rt.find("source").is_some()
    })?;
    assert!(rt.find(FIELD).is_none());
    assert!(!is_draft(&rt));
    Ok(())
}

#[test]
fn clicking_below_a_short_file_writes_at_its_end() -> Result<(), Box<dyn Error>> {
    let (_dir, mut rt) = open("below", "let a = 1;\n", None)?;
    rt.settle_all();
    rt.frame(0.1);
    let ([left, top, _, height], _) = rt.presented(SCROLL).ok_or("missing scroll")?;
    let (x, y) = (left + 120., top + height - 20.);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.);
    send(&mut rt, Key::Text("end".into()));
    assert_eq!(text(&rt), "let a = 1;\nend");
    Ok(())
}

#[test]
fn a_chat_path_without_its_first_folders_opens_the_file_or_asks_which() -> Result<(), Box<dyn Error>>
{
    const SHORT: &str = "host/src/wsl.rs";
    const FULL: &str = "crates/host/src/wsl.rs";
    let (dir, mut rt) = open("mention", "fn main() {}\n", None)?;
    for folder in ["crates/host/src", "crates/other/src"] {
        fs::create_dir_all(dir.0.join(folder))?;
        fs::write(dir.0.join(folder).join("lib.rs"), "")?;
    }
    fs::write(dir.0.join(FULL), "fn found() {}\n")?;
    let mention = |rt: &mut Runtime<State>, path: &str| {
        let (root, path) = (dir.0.clone(), path.into());
        rt.update(move |s, _| {
            s.home
                .editor
                .open_mention(&root, path, mention::Target::File { line: Some(1) });
        });
    };
    mention(&mut rt, SHORT);
    wait_for(&mut rt, &dir.0, |rt| {
        rt.state.home.editor.selected_path() == Some(Path::new(FULL))
    })?;
    mention(&mut rt, "src/lib.rs");
    let mut asked = None;
    for _ in 0..400 {
        step(&mut rt, &dir.0);
        asked = rt.state.home.editor.take_mention_choice();
        if asked.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(asked.as_deref(), Some("src/lib.rs"));
    assert_eq!(rt.state.home.editor.selected_path(), Some(Path::new(FULL)));
    Ok(())
}

#[test]
fn discarding_a_refused_save_shows_the_disk() -> Result<(), Box<dyn Error>> {
    let (dir, mut rt) = open("refused", "one\n", None)?;
    let root = dir.0.clone();
    let path = dir.0.join(FILE);
    press(&mut rt, FIELD);
    send(&mut rt, Key::Text("typed".into()));
    fs::write(&path, "three\n")?;
    let mut saved = false;
    rt.update(|s, _| saved = s.home.drafts.save(Path::new(FILE), &s.home.bridge));
    assert!(saved);
    step(&mut rt, &root);
    press(&mut rt, "Discard");
    wait_for(&mut rt, &root, |rt| text(rt) == "three\n")?;
    Ok(())
}

#[test]
fn a_file_named_in_a_chat_opens_on_the_first_visit_to_a_host() -> Result<(), Box<dyn Error>> {
    let dir = TestProject::new("first-visit", &[FILE])?;
    let link = krad_host::HostLink::Local;
    let mut rt = runtime(State::default());
    let root = dir.0.clone();
    rt.update(move |s, _| {
        let editor = &mut s.home.editor;
        editor.open_mention(&root, FILE.into(), mention::Target::File { line: None });
        let mut tx = Tx::default();
        let drafts = drafts::Model::default();
        assert!(!editor.poll_mention(None, &drafts, &mut tx));
        editor.set_remote(Some(&link));
    });
    wait_for(&mut rt, &dir.0, |rt| {
        rt.state.home.editor.selected_path() == Some(Path::new(FILE))
    })?;
    Ok(())
}
