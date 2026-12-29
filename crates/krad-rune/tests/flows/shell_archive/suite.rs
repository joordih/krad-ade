mod agents;
mod closed_chats;
mod management;
mod workers;
use super::*;
use crate::{runtime::bridge::Bridge, test_support::press, Page, State, WINDOW};
use krad_domain::{
    AgentPreset, ArchivedChat, ArchivedSession, ArchivedSessionId, ChatHome, EnvironmentData,
    EnvironmentName, LooseChat, TerminalId,
};
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use std::time::{Duration, Instant, SystemTime};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;
const FRAME: f64 = 1. / 60.;
const FIRST: TerminalId = TerminalId(12);
const LOOSE: TerminalId = TerminalId(14);

fn chat(terminal: TerminalId, title: &str) -> ArchivedChat {
    ArchivedChat {
        terminal,
        title: title.into(),
        harness: AgentPreset::ClaudeCode,
        resume: format!("resume-{}", terminal.as_u64())
            .parse()
            .unwrap_or_else(|_| unreachable!()),
        choice: krad_domain::ChatChoice::default(),
        bookmarks: krad_domain::ChatBookmarks::default(),
        checkpoints: krad_domain::ChatCheckpoints::default(),
    }
}

fn workspace() -> EnvironmentData {
    let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
    let group = env.add_group(std::env::temp_dir(), None);
    let other = env.add_group(std::env::temp_dir().join("elsewhere"), None);
    let closed = SystemTime::now();
    env.archive.sessions.push(ArchivedSession {
        id: ArchivedSessionId(1),
        group,
        name: "Parser".into(),
        look: krad_domain::SessionLook::default(),
        closed,
        chats: vec![chat(FIRST, "Tokenizer"), chat(TerminalId(13), "Grammar")],
        shells: Vec::new(),
        files: Vec::new(),
        lead: None,
        workers: Vec::new(),
        cloud: None,
    });
    env.archive.chats.push(LooseChat {
        group,
        home: ChatHome::Archived(ArchivedSessionId(1)),
        session_name: "Parser".into(),
        closed,
        chat: chat(LOOSE, "Detached"),
    });
    env.archive.chats.push(LooseChat {
        group: other,
        home: ChatHome::Gone,
        session_name: "Remote".into(),
        closed,
        chat: chat(TerminalId(42), "Other project"),
    });
    env
}

fn scene(env: EnvironmentData, bridge: Bridge) -> Runtime<State> {
    let mut state = State::default();
    state.home.profile = Load::Ready(Profile {
        environments: vec![env.into()],
        ..Profile::default()
    });
    state.home.bridge = bridge;
    state.home.page = Page::NewChat;
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    rt
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(FRAME);
}

fn wait(rt: &mut Runtime<State>) {
    let start = Instant::now();
    loop {
        rt.update(|s, tx| {
            s.home.bridge.poll(&mut s.home.chat, None, true);
            s.home.poll_archive(tx);
        });
        rt.frame(FRAME);
        if rt.state.home.bridge.connected() && !rt.state.home.archive.pending() {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "archive did not settle"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn open(rt: &mut Runtime<State>) {
    rt.update(|s, tx| s.home.open_archive(tx));
    rt.frame(FRAME);
    assert!(rt.find(FIND).is_some());
}

#[test]
fn archive_reopens_a_session_then_its_detached_chat_without_sending() -> Result {
    let env = workspace();
    let mut rt = scene(env.clone(), Bridge::for_project(env)?);
    wait(&mut rt);
    rt.update(crate::shell::commands::open_palette);
    rt.frame(FRAME);
    key(&mut rt, Key::Text(OPEN.into()));
    key(&mut rt, Key::Enter);
    assert!(rt.find(FIND).is_some());
    assert!(rt.find("archived-1").is_some());
    assert!(rt.find("archived-2").is_none());
    key(&mut rt, Key::Text("GRAMMAR".into()));
    assert!(rt.find("archived-1").is_none());
    key(&mut rt, Key::Enter);
    wait(&mut rt);
    assert_eq!(rt.state.home.archive.error(), None);
    let first = rt.state.home.tab_session().ok_or("missing session")?;
    assert_eq!(first.title, "Parser");
    assert_eq!(first.panes.len(), 2);
    assert_eq!(first.panes[0].id, FIRST);
    let id = first.id;
    open(&mut rt);
    press(&mut rt, "archived-0");
    wait(&mut rt);
    let session = rt.state.home.tab_session().ok_or("missing session")?;
    assert_eq!(session.id, id);
    assert_eq!(session.panes.len(), 3);
    let index = rt
        .state
        .home
        .detail
        .active(session)
        .ok_or("missing selection")?;
    assert_eq!(session.panes[index].id, LOOSE);
    open(&mut rt);
    assert!(rt.find("archived-0").is_none());
    Ok(())
}

#[test]
fn read_only_archive_filters_without_reopening_or_mounting_hidden_rows() {
    let mut env = workspace();
    let template = env.archive.chats[0].clone();
    for number in 100..5100 {
        env.archive.chats.push(LooseChat {
            chat: chat(TerminalId(number), &format!("Task {number}")),
            ..template.clone()
        });
    }
    let mut rt = scene(env, Bridge::default());
    open(&mut rt);
    assert!(rt.find("archived-0").is_some());
    assert!(rt.find("archived-5001").is_none());
    key(&mut rt, Key::Text("Task 5099".into()));
    assert!(rt.find("archived-0").is_some());
    assert!(rt.find("archived-1").is_none());
    key(&mut rt, Key::Enter);
    rt.update(|s, _| s.home.reopen(Target::Chat(LOOSE)));
    assert!(rt.find(FIND).is_some());
    assert!(!rt.state.home.archive.pending());
    assert_eq!(rt.state.home.archive.error(), None);
    assert_eq!(rt.state.home.page, Page::NewChat);
}

#[test]
fn a_replaced_archive_entry_is_not_reopened() -> Result {
    let env = workspace();
    let mut changed = env.clone();
    changed.archive.sessions[0].name = "Replacement".into();
    let mut rt = scene(env, Bridge::for_project(changed)?);
    wait(&mut rt);
    open(&mut rt);
    press(&mut rt, "archived-0");
    wait(&mut rt);
    assert!(rt.state.home.archive.error().is_some());
    assert!(rt.find(FIND).is_some());
    assert_eq!(rt.state.home.page, Page::NewChat);
    Ok(())
}

#[test]
fn closing_the_sheet_during_reopen_keeps_the_home_draft_and_focus_target() -> Result {
    let env = workspace();
    let mut rt = scene(env.clone(), Bridge::for_project(env)?);
    wait(&mut rt);
    rt.update(|s, tx| {
        s.home.start_chat.draft.replace_text("Not sent");
        tx.focus("new-chat-draft", false);
    });
    rt.frame(FRAME);
    open(&mut rt);
    rt.update(|s, tx| {
        s.home.reopen(Target::Chat(LOOSE));
        assert!(s.home.archive.pending());
        s.home.dismiss_archive(tx);
    });
    wait(&mut rt);
    assert_eq!(rt.state.home.page, Page::NewChat);
    assert_eq!(rt.state.home.start_chat.draft.text, "Not sent");
    assert_eq!(
        crate::test_support::focused(&rt).as_deref(),
        Some("new-chat-draft")
    );
    assert!(rt.state.home.group().is_some_and(|group| group
        .sessions
        .iter()
        .flat_map(|s| &s.panes)
        .any(|p| p.id == LOOSE)));
    Ok(())
}

#[test]
fn reopening_never_drops_archived_shells() -> Result {
    let mut env = workspace();
    env.archive.sessions[0]
        .shells
        .push(krad_domain::ArchivedShell {
            title: "Build".into(),
            cwd: None,
        });
    let mut rt = scene(env.clone(), Bridge::for_project(env)?);
    wait(&mut rt);
    open(&mut rt);
    key(&mut rt, Key::Enter);
    wait(&mut rt);
    assert_eq!(rt.state.home.archive.error(), None);
    let restored = rt.state.home.tab_session().ok_or("session not restored")?;
    assert_eq!(restored.panes.len(), 3);
    assert_eq!(restored.panes[2].title, "Build");
    assert_eq!(restored.panes[2].kind, krad_domain::NodeKind::Terminal);
    assert_eq!(rt.state.home.detail.active(restored), Some(0));
    assert_eq!(
        rt.state
            .home
            .environment()
            .ok_or("missing workspace")?
            .archive
            .sessions
            .len(),
        0
    );
    Ok(())
}

fn pinned(path: impl Into<std::path::PathBuf>) -> krad_domain::OpenFile {
    krad_domain::OpenFile {
        path: path.into(),
        pinned: true,
        view: krad_domain::FileView::Edit,
    }
}

#[test]
fn archived_file_loads_on_selection_and_opens_in_the_editor() -> Result {
    let mut env = workspace();
    let project = crate::features::palette::TestProject::new("archive-file", &["main.rs"])?;
    let root = project.0.clone();
    let path = std::path::Path::new("main.rs");
    env.groups[0].root = root.clone();
    env.archive.sessions[0].files.push(pinned(root.join(path)));
    let mut rt = scene(env.clone(), Bridge::for_project(env)?);
    wait(&mut rt);
    open(&mut rt);
    key(&mut rt, Key::Enter);
    wait(&mut rt);
    assert_eq!(rt.state.home.archive.error(), None);
    let restored = rt.state.home.tab_session().ok_or("missing session")?;
    assert_eq!(
        restored.panes[2]
            .file
            .as_ref()
            .map(|file| file.path.as_path()),
        Some(path)
    );
    assert_eq!(rt.state.home.detail.active(restored), Some(0));
    assert!(rt.find("session-file").is_none());
    let icon = format!("{}-file-icon", crate::test_support::tab_key(&rt, 2));
    assert!(rt.find(&icon).is_some());
    assert!(rt.state.home.editor.selected_path().is_none());
    crate::test_support::press_tab(&mut rt, 2);
    let start = Instant::now();
    while rt.find("session-file-lines").is_none() {
        rt.update(|s, tx| {
            s.home.poll_detail(tx);
        });
        rt.frame(FRAME);
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "missing file preview"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(rt.find("session-file-icon").is_some());
    assert!(rt.find("session-status").is_none());
    rt.update(|s, _| {
        s.home
            .drafts
            .scope(Some(("office".to_owned(), root.clone())), true);
    });
    rt.frame(FRAME);
    assert!(rt.find("Edit").is_none());
    let start = Instant::now();
    while rt.find("source-main.rs").is_none() {
        rt.update(|s, tx| {
            s.home.session_file.sync_document(&mut s.home.drafts);
            s.home.drafts.poll(tx, |_, _| {});
        });
        rt.frame(FRAME);
        assert!(start.elapsed() < Duration::from_secs(3), "missing draft");
        std::thread::sleep(Duration::from_millis(5));
    }
    press(&mut rt, "source-main.rs");
    key(&mut rt, Key::Text("held-draft".into()));
    assert!(rt.find("session-file-lines").is_none());
    press(&mut rt, "session-file-editor");
    assert!(rt
        .state
        .home
        .drafts
        .cursor(path)
        .is_some_and(|(edit, _)| edit.text.contains("held-draft")));
    assert_eq!(rt.state.home.page, Page::Editor);
    assert_eq!(rt.state.home.editor.project_root(), root);
    assert_eq!(rt.state.home.editor.selected_path(), Some(path));
    assert_eq!(std::fs::read_to_string(root.join(path))?, "fn main() {}\n");
    Ok(())
}

#[test]
fn saving_the_open_session_file_with_the_shortcut_attempts_a_save() -> Result {
    let mut env = workspace();
    let project = crate::features::palette::TestProject::new("archive-save", &["main.rs"])?;
    let root = project.0.clone();
    let path = std::path::Path::new("main.rs");
    env.groups[0].root = root.clone();
    env.archive.sessions[0].files.push(pinned(root.join(path)));
    let mut rt = scene(env.clone(), Bridge::for_project(env)?);
    wait(&mut rt);
    open(&mut rt);
    key(&mut rt, Key::Enter);
    wait(&mut rt);
    crate::test_support::press_tab(&mut rt, 2);
    let start = Instant::now();
    while rt.find("session-file-lines").is_none() {
        rt.update(|s, tx| {
            s.home.poll_detail(tx);
        });
        rt.frame(FRAME);
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "missing file preview"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    rt.update(|s, _| {
        s.home
            .drafts
            .scope(Some(("office".to_owned(), root.clone())), true);
    });
    rt.frame(FRAME);
    let start = Instant::now();
    while rt.find("source-main.rs").is_none() {
        rt.update(|s, tx| {
            s.home.session_file.sync_document(&mut s.home.drafts);
            s.home.drafts.poll(tx, |_, _| {});
        });
        rt.frame(FRAME);
        assert!(start.elapsed() < Duration::from_secs(3), "missing draft");
        std::thread::sleep(Duration::from_millis(5));
    }
    press(&mut rt, "source-main.rs");
    key(&mut rt, Key::Text("held-draft".into()));
    rt.update(|s, _| s.home.bridge = Bridge::default());
    rt.key(KeyEvent {
        key: Key::Command('s'),
        mods: Mods {
            cmd: true,
            ..Mods::default()
        },
    });
    rt.frame(FRAME);
    assert!(rt.find("draft-save-error-main.rs").is_some());
    assert_eq!(std::fs::read_to_string(root.join(path))?, "fn main() {}\n");
    Ok(())
}

#[test]
fn a_file_only_session_reopens_on_its_first_file() -> Result {
    let mut env = workspace();
    env.groups[0].root = env!("CARGO_MANIFEST_DIR").into();
    let session = &mut env.archive.sessions[0];
    session.chats.clear();
    session.files.push(pinned("Cargo.toml"));
    let mut rt = scene(env.clone(), Bridge::for_project(env)?);
    wait(&mut rt);
    open(&mut rt);
    key(&mut rt, Key::Enter);
    wait(&mut rt);
    assert_eq!(rt.state.home.archive.error(), None);
    assert!(rt.find("session-file-editor").is_some());
    assert!(rt.state.home.chat_key().is_none());
    Ok(())
}

#[test]
fn pinned_files_reject_paths_outside_the_project_and_invalid_commits() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut diff = pinned("main.rs");
    diff.view = krad_domain::FileView::Commit(krad_domain::review::CommitSha("invalid".into()));
    for file in [
        pinned("../a"),
        pinned(root),
        pinned(root.join("../a")),
        pinned(root.with_file_name("other").join("main.rs")),
        diff,
    ] {
        assert_eq!(crate::runtime::profile::project_file(root, &file), None);
    }
}

mod comparisons;
