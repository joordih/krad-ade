use super::super::Load;
use crate::{
    runtime::profile::{Environment, Group, Pane, Profile, Session},
    test_support::press,
    Page, State, WINDOW,
};
use krad_domain::{NodeKind, SessionId, TerminalId};
use krad_store::SideTab;
use rune::{Env, Runtime};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const WAIT: Duration = Duration::from_secs(5);
const TAB: &str = "Project files";
const EDITOR: &str = "project-file-editor";

struct Folder(PathBuf);

impl Folder {
    fn new() -> io::Result<Self> {
        let root = std::env::temp_dir().join(krad_domain::new_uuid());
        fs::create_dir_all(root.join("src"))?;
        fs::write(root.join("README.md"), "Read me first\n")?;
        fs::write(root.join("src/main.rs"), "fn main() {}\n")?;
        Ok(Self(root))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn scene(root: &Path) -> Runtime<State> {
    let id = TerminalId(1);
    let session = Session {
        id: Some(SessionId(1)),
        title: "Browse".into(),
        last_chat: Some(id),
        panes: vec![Pane {
            text_scale: krad_domain::TextScale::default(),
            id,
            cloud: false,
            title: "Browse".into(),
            kind: NodeKind::Chat,
            file: None,
            transcript: None,
            extension: None,
            lines: std::sync::Arc::default(),
        }],
        ..Session::default()
    };
    let mut state = State::default();
    state.home.show_snapshot(Profile {
        environments: vec![Environment {
            id: "local".into(),
            local: true,
            groups: vec![Group {
                name: "krad".into(),
                root: root.to_owned(),
                sessions: vec![session],
                ..Group::default()
            }],
            ..Environment::default()
        }],
        ..Profile::default()
    });
    state.home.detail.snapshot_side(SideTab::Changes, true);
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_strict_keys(true);
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<State>) {
    rt.settle_all();
    rt.frame(0.);
}

fn wait(rt: &mut Runtime<State>, what: &str, is_done: impl Fn(&Runtime<State>) -> bool) {
    let until = Instant::now() + WAIT;
    loop {
        rt.update(|s, tx| {
            s.home.poll_browser(tx);
        });
        settle(rt);
        if is_done(rt) {
            return;
        }
        assert!(Instant::now() < until, "{what}: {}", rt.a11y_json());
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn listed(rt: &mut Runtime<State>, path: &str) {
    let key = format!("project-file-{path}");
    wait(rt, path, |rt| rt.find(&key).is_some());
}

#[test]
fn project_files_are_browsed_and_read_in_their_own_tab() -> io::Result<()> {
    let folder = Folder::new()?;
    let mut rt = scene(&folder.0);
    press(&mut rt, "side-add-F");
    assert_eq!(rt.state.home.page, Page::Session);
    listed(&mut rt, "README.md");
    assert!(rt.find(TAB).is_some());
    press(&mut rt, "project-file-src");
    listed(&mut rt, "src/main.rs");
    press(&mut rt, "project-file-src/main.rs");
    wait(&mut rt, "source", |rt| rt.a11y_json().contains("fn main()"));
    assert_eq!(rt.state.home.page, Page::Session);
    assert!(rt.state.home.editor.project_root().as_os_str().is_empty());
    press(&mut rt, "project-file-src");
    settle(&mut rt);
    assert!(rt.find("project-file-src/main.rs").is_none());
    press(&mut rt, EDITOR);
    assert_eq!(rt.state.home.page, Page::Editor);
    assert_eq!(rt.state.home.editor.project_root(), folder.0);
    Ok(())
}

#[test]
fn refreshing_project_files_keeps_the_open_folders_and_reads_the_file_again() -> io::Result<()> {
    let folder = Folder::new()?;
    let mut rt = scene(&folder.0);
    press(&mut rt, "side-add-F");
    listed(&mut rt, "src");
    press(&mut rt, "project-file-src");
    listed(&mut rt, "src/main.rs");
    press(&mut rt, "project-file-src/main.rs");
    wait(&mut rt, "source", |rt| rt.a11y_json().contains("fn main()"));
    fs::write(folder.0.join("src/main.rs"), "fn changed() {}\n")?;
    fs::write(folder.0.join("src/lib.rs"), "")?;
    press(&mut rt, "Refresh project files");
    listed(&mut rt, "src/lib.rs");
    wait(&mut rt, "new source", |rt| {
        rt.a11y_json().contains("fn changed()")
    });
    fs::remove_dir_all(folder.0.join("src"))?;
    press(&mut rt, "Refresh project files");
    wait(&mut rt, "folder gone", |rt| {
        rt.find("project-file-src").is_none()
    });
    assert!(rt.find("project-file-README.md").is_some());
    assert!(!rt.a11y_json().contains("fn changed()"));
    Ok(())
}

#[test]
fn a_project_that_cannot_be_listed_says_so() -> io::Result<()> {
    let folder = Folder::new()?;
    let mut rt = scene(&folder.0.join("missing"));
    press(&mut rt, "side-add-F");
    wait(&mut rt, "problem", |rt| {
        rt.a11y_json().contains("No such file")
    });
    assert!(rt.find("Refresh project files").is_some());
    assert!(!matches!(rt.state.home.profile, Load::Failed(_)));
    Ok(())
}
