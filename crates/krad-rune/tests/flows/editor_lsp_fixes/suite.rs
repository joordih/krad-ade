use super::{
    super::{
        adapter::Roots,
        document::Stamp,
        server::Event,
        tests::{deliver, rust_plan, starting, FakeServer, Folder},
        LanguageServers,
    },
    find, params, text, Asked, FixAsk, FixRefused, FixState, Fixing, Found, Offer, QuickFix,
};
use crate::{
    features::drafts,
    features::editor::{DraftChange, Problem},
};
use krad_domain::{new_uuid, ProblemSeverity};
use krad_lsp::{
    file_uri,
    lsp_types::{Diagnostic, DiagnosticSeverity, Position, Range, TextEdit},
};
use rune::Tx;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{mpsc::channel, Arc},
    thread,
    time::{Duration, Instant},
};

const MAIN: &str = "src/main.rs";
const SOURCE: &str = "let a = b;\n";
const FIXED: &str = "let a = c;\n";
const WAIT: Duration = Duration::from_secs(5);
const TICK: Duration = Duration::from_millis(10);

fn edit(line: u32, from: u32, to: u32, text: &str) -> TextEdit {
    TextEdit {
        range: Range::new(Position::new(line, from), Position::new(line, to)),
        new_text: text.to_owned(),
    }
}

fn mismatched() -> Diagnostic {
    Diagnostic {
        range: Range::new(Position::new(0, 8), Position::new(0, 9)),
        severity: Some(DiagnosticSeverity::ERROR),
        message: "mismatched types".into(),
        ..Diagnostic::default()
    }
}

fn problem() -> Problem {
    Problem {
        severity: ProblemSeverity::Error,
        message: "mismatched types".into(),
        path: Some(PathBuf::from(MAIN)),
        line: Some(1),
    }
}

fn quick_fix(root: &Path, base: &str, edits: Vec<TextEdit>) -> QuickFix {
    QuickFix {
        title: "Change to c".into(),
        root: root.to_path_buf(),
        relative: MAIN.into(),
        line: Some(1),
        base: Stamp::from(base),
        edits,
    }
}

fn offer(title: &str) -> Offer {
    Offer {
        title: title.into(),
        edits: vec![edit(0, 8, 9, "c")],
    }
}

fn uri(root: &Path, relative: &str) -> Result<String, String> {
    file_uri(&root.join(relative))
        .map(|uri| uri.to_string())
        .map_err(|error| error.to_string())
}

fn change(uri: &str, text: &str) -> Value {
    json!({ "changes": { uri: [{
        "range": { "start": { "line": 0, "character": 8 }, "end": { "line": 0, "character": 9 } },
        "newText": text,
    }] } })
}

fn asking(root: &Path, servers: &mut LanguageServers, plan: &super::ServerPlan) {
    servers.fixing = Some(Fixing {
        asked: Some(Asked {
            ask: FixAsk(2),
            plan: plan.clone(),
            root: root.to_path_buf(),
            relative: MAIN.into(),
            base: Stamp::from(SOURCE),
        }),
        problem: problem(),
        state: FixState::Asking,
    });
}

fn state(servers: &LanguageServers) -> Option<&FixState> {
    servers.fixing().map(|fixing| &fixing.state)
}

fn ask_in_memory(root: &Path) -> Result<(FakeServer, thread::JoinHandle<Found>), String> {
    let (client, server) = FakeServer::start()?;
    let address = file_uri(&root.join(MAIN)).map_err(|error| error.to_string())?;
    let roots = Arc::new(Roots::new(&krad_host::HostLink::Local, root));
    let asked = params(address, mismatched());
    let finding =
        thread::spawn(move || futures::executor::block_on(find(client, asked, roots, MAIN.into())));
    Ok((server, finding))
}

fn shared(changes: &std::sync::mpsc::Receiver<DraftChange>, drafts: &mut drafts::Model) -> String {
    let mut tx = Tx::default();
    let deadline = Instant::now() + WAIT;
    while Instant::now() < deadline {
        drafts.poll(&mut tx, |_, _| {});
        if let Ok(DraftChange::Edited { text, .. }) = changes.try_recv() {
            return text;
        }
        thread::sleep(TICK);
    }
    String::new()
}

#[test]
fn edits_land_on_utf16_columns_and_keep_crlf_line_endings() {
    let text = "let 😀 = a;\r\nlet b = a;\r\n";
    let edits = [edit(1, 8, 9, "x"), edit(0, 9, 10, "x")];
    assert_eq!(
        text::apply(text, &edits).as_deref(),
        Some("let 😀 = x;\r\nlet b = x;\r\n")
    );
    assert_eq!(
        text::apply("a\n", &[edit(1, 0, 0, "b")]).as_deref(),
        Some("a\nb")
    );
    assert_eq!(
        text::apply("", &[edit(0, 0, 0, "x"), edit(0, 0, 0, "y")]).as_deref(),
        Some("xy")
    );
}

#[test]
fn edits_outside_the_text_or_overlapping_are_refused() {
    let refused = [
        ("let a;", vec![edit(5, 0, 0, "x")]),
        ("let a;", vec![edit(0, 9, 9, "x")]),
        ("let a;", vec![edit(0, 3, 1, "x")]),
        ("let a;", vec![edit(0, 0, 3, "x"), edit(0, 2, 4, "y")]),
        ("😀", vec![edit(0, 1, 1, "x")]),
        ("a\r\nb", vec![edit(0, 2, 2, "x")]),
    ];
    for (text, edits) in refused {
        assert_eq!(text::apply(text, &edits), None, "{edits:?}");
    }
}

#[test]
fn a_fix_applies_only_to_the_text_the_server_saw() {
    let root = Path::new("/project");
    let fix = quick_fix(root, SOURCE, vec![edit(0, 8, 9, "c")]);
    assert_eq!(fix.apply(SOURCE).as_deref(), Ok(FIXED));
    assert_eq!(fix.apply("let a = bb;\n"), Err(FixRefused::Stale));
    let outside = quick_fix(root, SOURCE, vec![edit(4, 0, 0, "x")]);
    assert_eq!(outside.apply(SOURCE), Err(FixRefused::Invalid));
}

#[test]
fn only_quick_fixes_that_edit_this_file_are_offered_and_none_runs_a_command() -> Result<(), String>
{
    let root = std::env::temp_dir().join(format!("krad-rune-fixes-{}", new_uuid()));
    let (here, there) = (uri(&root, MAIN)?, uri(&root, "src/lib.rs")?);
    let (mut server, finding) = ask_in_memory(&root)?;
    let request = server.next()?;
    assert_eq!(request["method"], "textDocument/codeAction");
    assert_eq!(request["params"]["textDocument"]["uri"], here.as_str());
    assert_eq!(request["params"]["context"]["only"], json!(["quickfix"]));
    assert_eq!(
        request["params"]["context"]["diagnostics"][0]["message"],
        "mismatched types"
    );
    server.answer(
        &request,
        &json!([
            { "title": "Run cargo fix", "command": "rust-analyzer.runFix" },
            {
                "title": "Fix and run",
                "kind": "quickfix",
                "edit": change(&here, "c"),
                "command": { "title": "Run", "command": "external.run" },
            },
            { "title": "Fix elsewhere", "kind": "quickfix", "edit": change(&there, "c") },
            { "title": "Extract", "kind": "refactor.extract", "edit": change(&here, "c") },
            {
                "title": "Disabled",
                "kind": "quickfix",
                "disabled": { "reason": "not here" },
                "edit": change(&here, "c"),
            },
            {
                "title": "Create module",
                "kind": "quickfix",
                "edit": { "documentChanges": [{ "kind": "create", "uri": uri(&root, "src/new.rs")? }] },
            },
            { "title": "Change to c", "kind": "quickfix", "isPreferred": true, "edit": change(&here, "c") },
            { "title": "Import c", "kind": "quickfix.import", "data": { "id": 7 } },
        ]),
    )?;
    let resolve = server.next()?;
    assert_eq!(resolve["method"], "codeAction/resolve");
    assert_eq!(resolve["params"]["data"]["id"], 7);
    server.answer(
        &resolve,
        &json!({ "title": "Import c", "kind": "quickfix.import", "edit": change(&here, "c") }),
    )?;
    let offers = finding.join().map_err(|_| "find panicked")??;
    let titles: Vec<&str> = offers.iter().map(|offer| offer.title.as_str()).collect();
    assert_eq!(titles, ["Change to c", "Import c"]);
    Ok(())
}

#[test]
fn a_server_error_is_reported_instead_of_offers() -> Result<(), String> {
    let root = std::env::temp_dir().join(format!("krad-rune-fixes-{}", new_uuid()));
    let (mut server, finding) = ask_in_memory(&root)?;
    let request = server.next()?;
    server.refuse(&request, "content modified")?;
    let found = finding.join().map_err(|_| "find panicked")?;
    assert!(found.is_err_and(|reason| reason.contains("content modified")));
    Ok(())
}

#[test]
fn stale_or_superseded_replies_never_replace_the_current_answer() -> Result<(), String> {
    let folder = Folder::create().map_err(|error| error.to_string())?;
    let plan = rust_plan(&folder.0)?;
    let mut servers = LanguageServers::default();
    let start = starting(&mut servers, &plan);
    asking(&folder.0, &mut servers, &plan);
    let reply = |ask, found| Event::Fixes {
        ask: FixAsk(ask),
        found,
    };
    deliver(&mut servers, &plan, start, reply(1, Ok(vec![offer("Old")])));
    deliver(
        &mut servers,
        &plan,
        start.next(),
        reply(2, Ok(vec![offer("Other start")])),
    );
    assert!(!servers.receive());
    assert_eq!(state(&servers), Some(&FixState::Asking));
    assert_eq!(servers.chosen_fix(0), Err(FixRefused::Unavailable));
    deliver(
        &mut servers,
        &plan,
        start,
        reply(2, Err("content modified".into())),
    );
    deliver(
        &mut servers,
        &plan,
        start,
        reply(2, Ok(vec![offer("Late")])),
    );
    assert!(servers.receive());
    assert_eq!(
        state(&servers),
        Some(&FixState::Failed("content modified".into()))
    );
    asking(&folder.0, &mut servers, &plan);
    deliver(
        &mut servers,
        &plan,
        start,
        reply(2, Ok(vec![offer("Change to c")])),
    );
    assert!(servers.receive());
    let chosen = servers
        .chosen_fix(0)
        .map_err(|refused| refused.to_string())?;
    assert_eq!(
        chosen,
        quick_fix(&folder.0, SOURCE, vec![edit(0, 8, 9, "c")])
    );
    assert_eq!(servers.chosen_fix(1), Err(FixRefused::Unavailable));
    Ok(())
}

#[test]
fn a_server_that_stops_while_asking_leaves_nothing_to_apply() -> Result<(), String> {
    let folder = Folder::create().map_err(|error| error.to_string())?;
    let plan = rust_plan(&folder.0)?;
    let mut servers = LanguageServers::default();
    let start = starting(&mut servers, &plan);
    deliver(
        &mut servers,
        &plan,
        start,
        Event::Diagnostics {
            path: MAIN.into(),
            diagnostics: vec![mismatched()],
        },
    );
    servers.receive();
    assert!(servers.fixable(&problem()));
    servers.ask_fix(&folder.0, &problem(), Instant::now());
    assert_eq!(
        state(&servers),
        Some(&FixState::Refused(FixRefused::Unavailable))
    );
    asking(&folder.0, &mut servers, &plan);
    deliver(&mut servers, &plan, start, Event::Failed("stopped".into()));
    assert!(servers.receive());
    assert!(!servers.fixable(&problem()));
    assert_eq!(
        state(&servers),
        Some(&FixState::Refused(FixRefused::Unavailable))
    );
    let unknown = Problem {
        line: Some(9),
        ..problem()
    };
    servers.ask_fix(&folder.0, &unknown, Instant::now());
    assert_eq!(
        state(&servers),
        Some(&FixState::Refused(FixRefused::Unavailable))
    );
    servers.dismiss_fix();
    assert!(servers.fixing().is_none());
    Ok(())
}

#[test]
fn a_chosen_fix_lands_in_the_draft_only_while_the_file_is_editable() -> Result<(), String> {
    let folder = Folder::create().map_err(|error| error.to_string())?;
    fs::create_dir_all(folder.0.join("src")).map_err(|error| error.to_string())?;
    fs::write(folder.0.join(MAIN), SOURCE).map_err(|error| error.to_string())?;
    let project = Some(("local".to_owned(), folder.0.clone()));
    let fix = quick_fix(&folder.0, SOURCE, vec![edit(0, 8, 9, "c")]);
    let mut drafts = drafts::Model::default();
    drafts.scope(project.clone(), false);
    assert_eq!(drafts.apply_fix(&fix), Err(FixRefused::ReadOnly));
    drafts.scope(project, true);
    let (sink, changes) = channel();
    drafts.bind_editor(Some(sink));
    assert_eq!(drafts.apply_fix(&fix), Err(FixRefused::Opening));
    wait_for_file(&mut drafts);
    assert_eq!(drafts.apply_fix(&fix), Ok(()));
    assert_eq!(shared(&changes, &mut drafts), FIXED);
    assert_eq!(drafts.apply_fix(&fix), Err(FixRefused::Stale));
    let next = quick_fix(&folder.0, FIXED, vec![edit(0, 4, 5, "z")]);
    assert_eq!(drafts.apply_fix(&next), Ok(()));
    assert_eq!(shared(&changes, &mut drafts), "let z = c;\n");
    let elsewhere = quick_fix(Path::new("/elsewhere"), SOURCE, Vec::new());
    assert_eq!(drafts.apply_fix(&elsewhere), Err(FixRefused::Unavailable));
    assert_eq!(
        fs::read_to_string(folder.0.join(MAIN)).map_err(|error| error.to_string())?,
        SOURCE
    );
    Ok(())
}

#[test]
fn a_fix_for_a_file_that_changed_on_disk_is_not_applied() -> Result<(), String> {
    let folder = Folder::create().map_err(|error| error.to_string())?;
    fs::create_dir_all(folder.0.join("src")).map_err(|error| error.to_string())?;
    fs::write(folder.0.join(MAIN), "let a = bb;\n").map_err(|error| error.to_string())?;
    let mut drafts = drafts::Model::default();
    drafts.scope(Some(("local".to_owned(), folder.0.clone())), true);
    let (sink, changes) = channel();
    drafts.bind_editor(Some(sink));
    let fix = quick_fix(&folder.0, SOURCE, vec![edit(0, 8, 9, "c")]);
    assert_eq!(drafts.apply_fix(&fix), Err(FixRefused::Opening));
    wait_for_file(&mut drafts);
    assert_eq!(drafts.apply_fix(&fix), Err(FixRefused::Stale));
    assert!(changes.try_recv().is_err());
    Ok(())
}

fn wait_for_file(drafts: &mut drafts::Model) {
    let mut tx = Tx::default();
    let deadline = Instant::now() + WAIT;
    while drafts.opening(Path::new(MAIN)) {
        assert!(Instant::now() < deadline);
        drafts.poll(&mut tx, |_, _| {});
        thread::sleep(TICK);
    }
}
mod interaction;
