use super::{
    adapter,
    document::{self, Drafts, Held, Stamp, Step, DRAFT_PAUSE},
    sync::{advance, Link},
    Document, DraftChange, DraftRevision, Event, LanguageServers, Life, Message, Reply, Slot,
    StartId, Target,
};
use super::{install, ServerPlan};
use crate::features::editor::Problem;
use krad_domain::{new_uuid, ProblemSeverity};
use krad_extensions::LanguageTools;
use krad_host::HostLink;
use krad_lsp::lsp_types::{Diagnostic, DiagnosticSeverity, Position, Range};
use krad_lsp::{file_uri, LspClient, ServerSettings};
use rune::Tx;
use serde_json::Value;
use std::{
    fs,
    io::{self, BufReader, PipeWriter, Write},
    path::{Path, PathBuf},
    sync::mpsc::{channel, Receiver, Sender},
    time::{Duration, Instant},
};

const WRITE_WAIT: Duration = Duration::from_secs(5);
const HEADER_END: &[u8] = b"\r\n\r\n";
const LENGTH_HEADER: &str = "Content-Length:";
const INTERNAL_ERROR: i64 = -32603;

pub(super) struct Folder(pub(super) PathBuf);

impl Folder {
    pub(super) fn create() -> io::Result<Self> {
        let path = std::env::temp_dir().join(format!("krad-rune-language-{}", new_uuid()));
        fs::create_dir_all(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap_or_default();
    }
}

fn diagnostic(line: u32, severity: Option<DiagnosticSeverity>, message: &str) -> Diagnostic {
    Diagnostic {
        range: Range::new(Position::new(line, 4), Position::new(line, 9)),
        severity,
        message: message.to_owned(),
        ..Diagnostic::default()
    }
}

fn mismatched(line: u32) -> Diagnostic {
    diagnostic(line, Some(DiagnosticSeverity::ERROR), "mismatched types")
}

pub(super) fn rust_plan(config: &Path) -> Result<ServerPlan, String> {
    let tools = LanguageTools::load(config, &[]).map_err(|error| error.to_string())?;
    let language = tools
        .catalog()
        .for_path(Path::new("src/main.rs"))
        .ok_or("no Rust language")?;
    tools
        .plan(language)
        .map(Into::into)
        .ok_or_else(|| "no Rust server".to_owned())
}

fn error_at(path: &str, line: usize) -> Problem {
    Problem {
        severity: ProblemSeverity::Error,
        message: "mismatched types".into(),
        path: Some(PathBuf::from(path)),
        line: Some(line),
    }
}

pub(super) fn starting(servers: &mut LanguageServers, plan: &ServerPlan) -> StartId {
    let start = servers.last_start.next();
    servers.last_start = start;
    servers.slots.insert(
        plan.clone(),
        Slot::Starting {
            start,
            server: None,
        },
    );
    start
}

pub(super) fn deliver(
    servers: &mut LanguageServers,
    plan: &ServerPlan,
    start: StartId,
    event: Event,
) {
    servers
        .inbox
        .send
        .send(Message {
            plan: plan.clone(),
            start,
            event,
        })
        .unwrap_or_default();
}

#[test]
fn a_diagnostic_becomes_a_problem_on_its_one_based_line() {
    let problem = adapter::problem(
        Path::new("src/main.rs"),
        &diagnostic(
            0,
            Some(DiagnosticSeverity::WARNING),
            "\n  unused variable: `x`  \nhelp: prefix it",
        ),
    );
    assert_eq!(
        problem,
        Problem {
            severity: ProblemSeverity::Warning,
            message: "unused variable: `x`".into(),
            path: Some(PathBuf::from("src/main.rs")),
            line: Some(1),
        }
    );
}

#[test]
fn severities_follow_the_protocol_and_default_to_errors() {
    let severity = |level| adapter::severity(&diagnostic(3, level, "x"));
    assert_eq!(severity(None), ProblemSeverity::Error);
    assert_eq!(
        severity(Some(DiagnosticSeverity::ERROR)),
        ProblemSeverity::Error
    );
    assert_eq!(
        severity(Some(DiagnosticSeverity::INFORMATION)),
        ProblemSeverity::Info
    );
    assert_eq!(
        severity(Some(DiagnosticSeverity::HINT)),
        ProblemSeverity::Hint
    );
}

#[test]
fn a_file_lists_its_problems_by_line() {
    let problems = adapter::problems(
        Path::new("lib.rs"),
        &[
            diagnostic(9, Some(DiagnosticSeverity::WARNING), "late"),
            diagnostic(1, Some(DiagnosticSeverity::ERROR), "early"),
        ],
    );
    let lines: Vec<_> = problems.iter().map(|problem| problem.line).collect();
    assert_eq!(lines, [Some(2), Some(10)]);
}

#[test]
fn published_addresses_are_read_relative_to_the_project() -> io::Result<()> {
    let folder = Folder::create()?;
    let roots = adapter::Roots::new(&HostLink::Local, &folder.0);
    let inside = file_uri(&folder.0.join("src/main.rs")).map_err(io::Error::other)?;
    let outside = file_uri(Path::new("/elsewhere/main.rs")).map_err(io::Error::other)?;
    let project = file_uri(&folder.0).map_err(io::Error::other)?;
    assert_eq!(roots.relative(&inside), Some(PathBuf::from("src/main.rs")));
    assert_eq!(roots.relative(&outside), None);
    assert_eq!(roots.relative(&project), None);
    Ok(())
}

#[test]
fn the_store_keeps_each_file_and_merges_its_sources() {
    let mut store = adapter::Store::default();
    assert!(store.set("a", "src/b.rs".into(), vec![error_at("src/b.rs", 4)]));
    assert!(store.set("b", "src/b.rs".into(), vec![error_at("src/b.rs", 2)]));
    assert!(store.set("a", "src/a.rs".into(), vec![error_at("src/a.rs", 7)]));
    assert!(!store.set("a", "src/a.rs".into(), vec![error_at("src/a.rs", 7)]));
    let shown: Vec<_> = store
        .problems()
        .into_iter()
        .map(|problem| (problem.path, problem.line))
        .collect();
    assert_eq!(
        shown,
        [
            (Some(PathBuf::from("src/a.rs")), Some(7)),
            (Some(PathBuf::from("src/b.rs")), Some(2)),
            (Some(PathBuf::from("src/b.rs")), Some(4)),
        ]
    );
    assert!(store.set("a", "src/a.rs".into(), Vec::new()));
    assert!(store.forget_path(Path::new("src/b.rs")));
    assert_eq!(store.problems(), Vec::<Problem>::new());
    assert!(!store.forget_source(&"a"));
}

#[test]
fn documents_are_read_only_inside_the_project() -> io::Result<()> {
    let folder = Folder::create()?;
    fs::create_dir_all(folder.0.join("src"))?;
    fs::write(folder.0.join("src/main.rs"), "fn main() {}\n")?;
    fs::write(folder.0.join("blob.bin"), [0_u8, 1, 2])?;
    assert_eq!(
        document::read(&HostLink::Local, &folder.0, Path::new("src/main.rs"))?,
        "fn main() {}\n"
    );
    assert!(document::read(&HostLink::Local, &folder.0, Path::new("../main.rs")).is_err());
    assert!(document::read(&HostLink::Local, &folder.0, Path::new("blob.bin")).is_err());
    assert!(document::read(
        &HostLink::Local,
        Path::new("relative"),
        Path::new("src/main.rs")
    )
    .is_err());
    Ok(())
}

#[test]
fn without_a_setup_nothing_starts() {
    let mut servers = LanguageServers::default();
    assert!(!servers.use_setup(None));
    assert!(servers.slots.is_empty());
    assert_eq!(servers.problems(), Vec::<Problem>::new());
}

#[test]
fn published_diagnostics_reach_the_problems_until_the_server_goes_away() -> Result<(), String> {
    let folder = Folder::create().map_err(|error| error.to_string())?;
    let plan = rust_plan(&folder.0)?;
    let mut servers = LanguageServers::default();
    let start = starting(&mut servers, &plan);
    let problems = vec![error_at("src/main.rs", 3)];
    deliver(
        &mut servers,
        &plan,
        start,
        Event::Diagnostics {
            path: "src/main.rs".into(),
            diagnostics: vec![mismatched(2)],
        },
    );
    deliver(
        &mut servers,
        &plan,
        start.next(),
        Event::Diagnostics {
            path: "src/lib.rs".into(),
            diagnostics: vec![mismatched(0)],
        },
    );
    assert!(servers.receive());
    assert_eq!(servers.problems(), problems);
    deliver(
        &mut servers,
        &plan,
        start,
        Event::Unavailable(install::Missing::server(&plan.server, &HostLink::Local)),
    );
    assert!(servers.receive());
    let notice = servers.problems();
    assert_eq!(notice.len(), 1);
    assert_eq!(notice[0].path, None);
    assert_eq!(notice[0].severity, ProblemSeverity::Info);
    deliver(
        &mut servers,
        &plan,
        start,
        Event::Diagnostics {
            path: "src/main.rs".into(),
            diagnostics: vec![mismatched(2)],
        },
    );
    assert!(!servers.receive());
    Ok(())
}

#[test]
fn closing_a_tab_forgets_its_diagnostics_and_leaving_forgets_the_rest() -> Result<(), String> {
    let folder = Folder::create().map_err(|error| error.to_string())?;
    let plan = rust_plan(&folder.0)?;
    let mut servers = LanguageServers::default();
    let start = starting(&mut servers, &plan);
    for path in ["src/main.rs", "src/lib.rs"] {
        servers.documents.insert(
            path.into(),
            Document {
                target: Some(Target {
                    plan: plan.clone(),
                    language: "rust".into(),
                }),
                life: Life::Closed,
            },
        );
        deliver(
            &mut servers,
            &plan,
            start,
            Event::Diagnostics {
                path: path.into(),
                diagnostics: vec![mismatched(1)],
            },
        );
    }
    servers.receive();
    assert!(servers.close(&folder.0, Path::new("src/lib.rs")));
    assert_eq!(servers.problems(), [error_at("src/main.rs", 2)]);
    assert!(servers.leave_project());
    assert_eq!(servers.problems(), Vec::<Problem>::new());
    assert!(servers.slots.is_empty());
    Ok(())
}

struct Written(Sender<Vec<u8>>);

impl Write for Written {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.send(bytes.to_vec()).map_err(io::Error::other)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(super) struct FakeServer {
    written: Receiver<Vec<u8>>,
    unread: Vec<u8>,
    output: PipeWriter,
}

impl FakeServer {
    pub(super) fn start() -> Result<(LspClient, Self), String> {
        let (reader, output) = io::pipe().map_err(|error| error.to_string())?;
        let (send, written) = channel();
        let (client, _events) = LspClient::over(
            BufReader::new(reader),
            Written(send),
            ServerSettings::default(),
        )
        .map_err(|error| error.to_string())?;
        Ok((
            client,
            Self {
                written,
                unread: Vec::new(),
                output,
            },
        ))
    }

    pub(super) fn next(&mut self) -> Result<Value, String> {
        loop {
            if let Some(message) = self.frame()? {
                return Ok(message);
            }
            let bytes = self
                .written
                .recv_timeout(WRITE_WAIT)
                .map_err(|error| error.to_string())?;
            self.unread.extend(bytes);
        }
    }

    fn frame(&mut self) -> Result<Option<Value>, String> {
        let Some(end) = self
            .unread
            .windows(HEADER_END.len())
            .position(|window| window == HEADER_END)
        else {
            return Ok(None);
        };
        let header = String::from_utf8_lossy(&self.unread[..end]).into_owned();
        let length: usize = header
            .lines()
            .find_map(|line| line.strip_prefix(LENGTH_HEADER))
            .ok_or("no length")?
            .trim()
            .parse()
            .map_err(|error: std::num::ParseIntError| error.to_string())?;
        let body = end + HEADER_END.len();
        if self.unread.len() < body + length {
            return Ok(None);
        }
        let message = serde_json::from_slice(&self.unread[body..body + length])
            .map_err(|error| error.to_string())?;
        self.unread.drain(..body + length);
        Ok(Some(message))
    }

    pub(super) fn answer(&mut self, request: &Value, result: &Value) -> Result<(), String> {
        self.send(&serde_json::json!({ "jsonrpc": "2.0", "id": request["id"], "result": result }))
    }

    pub(super) fn refuse(&mut self, request: &Value, message: &str) -> Result<(), String> {
        self.send(&serde_json::json!({
            "jsonrpc": "2.0",
            "id": request["id"],
            "error": { "code": INTERNAL_ERROR, "message": message },
        }))
    }

    fn send(&mut self, message: &Value) -> Result<(), String> {
        let body = serde_json::to_vec(message).map_err(|error| error.to_string())?;
        write!(self.output, "{LENGTH_HEADER} {}\r\n\r\n", body.len())
            .and_then(|()| self.output.write_all(&body))
            .map_err(|error| error.to_string())
    }

    fn silent(&self) -> bool {
        self.unread.is_empty() && self.written.recv_timeout(DRAFT_PAUSE).is_err()
    }
}

fn link<'a>(client: &'a LspClient, root: &'a Path, plan: &ServerPlan) -> Link<'a> {
    let (events, _) = channel();
    Link {
        client,
        host: &HostLink::Local,
        root,
        relative: Path::new("src/main.rs"),
        language: "rust",
        pulls: false,
        reply: Reply {
            plan: plan.clone(),
            start: StartId::default(),
            events,
            waker: None,
        },
    }
}

fn edited(root: &Path, revision: DraftRevision, text: &str) -> DraftChange {
    DraftChange::Edited {
        root: root.to_path_buf(),
        relative: "src/main.rs".into(),
        revision,
        text: text.to_owned(),
    }
}

fn sent_text(message: &Value) -> Option<&str> {
    message["params"]["contentChanges"][0]["text"]
        .as_str()
        .or_else(|| message["params"]["textDocument"]["text"].as_str())
}

#[test]
fn a_draft_waits_for_a_pause_before_it_is_shared() {
    let mut drafts = Drafts::default();
    let root = Path::new("/project");
    let relative = Path::new("src/main.rs");
    let typed = Instant::now();
    let revision = DraftRevision::default().next();
    drafts.edit(
        root.into(),
        relative.into(),
        revision,
        "fn main".into(),
        typed,
    );
    let draft = drafts.latest(root, relative);
    let disk = Stamp::from("");
    assert_eq!(
        document::step(Held::Disk(disk), draft, typed),
        Step::Wait(DRAFT_PAUSE)
    );
    assert_eq!(
        document::step(Held::Disk(disk), draft, typed + DRAFT_PAUSE),
        Step::Share
    );
    assert_eq!(
        document::step(Held::Draft(revision), draft, typed + DRAFT_PAUSE),
        Step::Idle
    );
    assert_eq!(
        document::step(Held::Draft(revision), None, typed),
        Step::Revert
    );
    assert_eq!(document::step(Held::Disk(disk), None, typed), Step::Idle);
}

#[test]
fn drafts_keep_their_newest_revision_and_their_own_project() {
    let mut drafts = Drafts::default();
    let relative = Path::new("src/main.rs");
    let (here, there) = (Path::new("/here"), Path::new("/there"));
    let now = Instant::now();
    let first = DraftRevision::default().next();
    let second = first.next();
    drafts.edit(here.into(), relative.into(), second, "new".into(), now);
    drafts.edit(here.into(), relative.into(), first, "old".into(), now);
    drafts.edit(
        there.into(),
        relative.into(),
        first,
        "elsewhere".into(),
        now,
    );
    let text = |drafts: &Drafts, root: &Path| {
        drafts
            .latest(root, relative)
            .map(|draft| draft.text.clone())
    };
    assert_eq!(text(&drafts, here).as_deref(), Some("new"));
    assert_eq!(text(&drafts, there).as_deref(), Some("elsewhere"));
    drafts.forget(there, relative);
    assert_eq!(text(&drafts, there), None);
    assert_eq!(text(&drafts, here).as_deref(), Some("new"));
}

#[test]
fn a_saved_draft_of_another_project_is_forgotten_without_touching_this_one() {
    let mut servers = LanguageServers::default();
    let (here, there) = (Path::new("/here"), Path::new("/there"));
    let relative = Path::new("src/main.rs");
    let sink = servers.draft_sink();
    let revision = DraftRevision::default().next();
    for change in [
        edited(here, revision, "draft"),
        edited(there, revision, "other"),
        DraftChange::Saved {
            root: there.into(),
            relative: relative.into(),
            text: "other".into(),
        },
    ] {
        sink.send(change).unwrap_or_default();
    }
    assert!(!servers.receive_drafts(here, Instant::now()));
    assert!(servers.drafts.latest(there, relative).is_none());
    assert_eq!(
        servers
            .drafts
            .latest(here, relative)
            .map(|draft| draft.text.as_str()),
        Some("draft")
    );
}

#[test]
fn typing_reaches_the_server_as_versioned_changes_without_reading_the_file() -> Result<(), String> {
    let folder = Folder::create().map_err(|error| error.to_string())?;
    let plan = rust_plan(&folder.0)?;
    let root = folder.0.join("missing");
    let (client, mut server) = FakeServer::start()?;
    let link = link(&client, &root, &plan);
    let mut drafts = Drafts::default();
    let mut life = Life::Closed;
    let mut tx = Tx::default();
    let start = Instant::now();
    let first = DraftRevision::default().next();
    drafts.edit(
        root.clone(),
        link.relative.into(),
        first,
        "fn a".into(),
        start,
    );
    let draft = drafts.latest(&root, link.relative);
    advance(&mut life, &link, draft, &mut tx, start).map_err(|error| error.to_string())?;
    let opened = server.next()?;
    assert_eq!(opened["method"], "textDocument/didOpen");
    assert_eq!(sent_text(&opened), Some("fn a"));
    let second = first.next();
    let typed = start + DRAFT_PAUSE;
    drafts.edit(
        root.clone(),
        link.relative.into(),
        second,
        "fn ab".into(),
        typed,
    );
    let draft = drafts.latest(&root, link.relative);
    let waited =
        advance(&mut life, &link, draft, &mut tx, typed).map_err(|error| error.to_string())?;
    assert_eq!(waited, Some(DRAFT_PAUSE));
    assert!(server.silent());
    advance(&mut life, &link, draft, &mut tx, typed + DRAFT_PAUSE)
        .map_err(|error| error.to_string())?;
    let changed = server.next()?;
    assert_eq!(changed["method"], "textDocument/didChange");
    assert_eq!(sent_text(&changed), Some("fn ab"));
    assert!(
        changed["params"]["textDocument"]["version"].as_i64()
            > opened["params"]["textDocument"]["version"].as_i64()
    );
    advance(&mut life, &link, draft, &mut tx, typed + DRAFT_PAUSE)
        .map_err(|error| error.to_string())?;
    assert!(server.silent());
    assert!(matches!(life, Life::Open(Held::Draft(revision)) if revision == second));
    Ok(())
}

#[test]
fn a_discarded_draft_reverts_the_server_to_the_file_on_disk() -> Result<(), String> {
    let folder = Folder::create().map_err(|error| error.to_string())?;
    let plan = rust_plan(&folder.0)?;
    fs::create_dir_all(folder.0.join("src")).map_err(|error| error.to_string())?;
    fs::write(folder.0.join("src/main.rs"), "fn disk() {}\n").map_err(|error| error.to_string())?;
    let (client, mut server) = FakeServer::start()?;
    let link = link(&client, &folder.0, &plan);
    let mut drafts = Drafts::default();
    let now = Instant::now();
    let revision = DraftRevision::default().next();
    drafts.edit(
        folder.0.clone(),
        link.relative.into(),
        revision,
        "fn draft".into(),
        now,
    );
    let mut life = Life::Closed;
    let mut tx = Tx::default();
    advance(
        &mut life,
        &link,
        drafts.latest(&folder.0, link.relative),
        &mut tx,
        now,
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(sent_text(&server.next()?), Some("fn draft"));
    drafts.forget(&folder.0, link.relative);
    let deadline = Instant::now() + WRITE_WAIT;
    while !matches!(life, Life::Open(Held::Disk(_))) && Instant::now() < deadline {
        advance(&mut life, &link, None, &mut tx, Instant::now())
            .map_err(|error| error.to_string())?;
        std::thread::sleep(Duration::from_millis(10));
    }
    let reverted = server.next()?;
    assert_eq!(reverted["method"], "textDocument/didChange");
    assert_eq!(sent_text(&reverted), Some("fn disk() {}\n"));
    Ok(())
}

mod installed;
