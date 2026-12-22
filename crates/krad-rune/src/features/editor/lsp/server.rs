use super::ServerPlan;
use super::{
    adapter::{self, Roots},
    fixes::{FixAsk, Found},
};
use futures::{future::BoxFuture, FutureExt, StreamExt};
use krad_domain::ServerRuntimePaths;
use krad_extensions::host::HostLink;
use krad_lsp::lsp_types::{
    request::DocumentDiagnosticRequest, Diagnostic, DocumentDiagnosticParams, PartialResultParams,
    TextDocumentIdentifier, WorkDoneProgressParams,
};
use krad_lsp::{file_uri, LanguageServer, LspClient, ServerEvent, ServerSettings};
use std::{
    io,
    path::{Path, PathBuf},
    sync::{mpsc::Sender, Arc},
    task::{Context, Waker},
    thread,
    time::{Duration, Instant},
};

const SERVER_THREAD: &str = "rune-language-server";
const PULL_DELAY: Duration = Duration::from_millis(400);
const PULL_ATTEMPTS: u32 = 3;
const EVENTS_PER_FRAME: usize = 32;
const STOPPED: &str = "stopped";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct StartId(u64);

impl StartId {
    pub(super) const fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

pub(super) struct Pending {
    pub(super) start: StartId,
    pub(super) path: Option<PathBuf>,
    due: Instant,
    work: BoxFuture<'static, ()>,
}

impl Pending {
    pub(super) fn now(start: StartId, work: BoxFuture<'static, ()>) -> Self {
        Self {
            start,
            path: None,
            due: Instant::now(),
            work,
        }
    }

    pub(super) fn delay(&self, now: Instant) -> Option<Duration> {
        self.due.checked_duration_since(now)
    }

    pub(super) fn waiting(&mut self, now: Instant, waker: &Waker) -> bool {
        now < self.due
            || self
                .work
                .as_mut()
                .poll(&mut Context::from_waker(waker))
                .is_pending()
    }
}

pub(super) enum Event {
    Pending(Pending),
    Spawned(Box<LanguageServer>),
    Ready {
        pulls: bool,
        roots: Arc<Roots>,
    },
    Unavailable(String),
    Failed(String),
    Diagnostics {
        path: PathBuf,
        diagnostics: Vec<Diagnostic>,
    },
    Fixes {
        ask: FixAsk,
        found: Found,
    },
}

pub(super) struct Message {
    pub(super) plan: ServerPlan,
    pub(super) start: StartId,
    pub(super) event: Event,
}

#[derive(Clone)]
pub(super) struct Reply {
    pub(super) plan: ServerPlan,
    pub(super) start: StartId,
    pub(super) events: Sender<Message>,
    pub(super) waker: Option<Waker>,
}

impl Reply {
    pub(super) fn send(&self, event: Event) -> bool {
        let sent = self
            .events
            .send(Message {
                plan: self.plan.clone(),
                start: self.start,
                event,
            })
            .is_ok();
        if sent {
            if let Some(waker) = &self.waker {
                waker.wake_by_ref();
            }
        }
        sent
    }
}

pub(super) struct Launch {
    pub(super) search: crate::features::editor::toolchains::Search,
    pub(super) root: PathBuf,
    pub(super) chosen: ServerRuntimePaths,
    pub(super) reply: Reply,
}

pub(super) fn spawn(launch: Launch) -> io::Result<()> {
    thread::Builder::new()
        .name(SERVER_THREAD.to_owned())
        .spawn(move || run(&launch))
        .map(drop)
}

fn configure(
    search: &crate::features::editor::toolchains::Search,
    plan: &ServerPlan,
    folder: &std::path::Path,
    launch: krad_domain::ServerLaunch,
    sections: serde_json::Value,
) -> Result<(krad_domain::ServerLaunch, serde_json::Value), String> {
    let (Some(scope), Some(spec)) = (&plan.scope, search.tools.server_toolchain(&plan.server))
    else {
        return Ok((launch, sections));
    };
    let options = search.options(scope.clone(), None)?;
    let effective =
        krad_domain::EffectiveToolchain::resolve(&options.selection, &options.candidates);
    let link = HostLink::Local;
    let overlay = krad_extensions::handoff(spec, effective.toolchain(), |c| {
        krad_extensions::project_config_present(&link, folder, c)
    });
    Ok((
        krad_extensions::launch_with(launch, &overlay, &link),
        krad_extensions::merged_settings(sections, &overlay),
    ))
}

fn locate(launch: &Launch, folder: &std::path::Path) -> Option<krad_domain::ServerLaunch> {
    let reply = &launch.reply;
    let chosen = &launch.chosen;
    let plan = &reply.plan.server;
    let tools = &launch.search.tools;
    let link = HostLink::Local;
    if let Some(missing) = tools.missing_server_runtime_on(&link, None, plan, chosen) {
        reply.send(Event::Unavailable(format!(
            "{} needs {}, which is not installed",
            plan.package, missing.name
        )));
        return None;
    }
    let Some(found) = tools.locate_on(&link, None, plan, folder, chosen) else {
        reply.send(Event::Unavailable(format!(
            "{} is not installed",
            plan.package
        )));
        return None;
    };
    Some(found)
}
fn run(launch: &Launch) {
    let Launch {
        search,
        root,
        reply,
        ..
    } = launch;
    let plan = &reply.plan.server;
    let tools = &search.tools;
    let folder = reply
        .plan
        .scope
        .as_ref()
        .map_or_else(|| root.clone(), krad_domain::ToolchainScope::folder);
    let link = HostLink::Local;
    let Some(found) = locate(launch, &folder) else {
        return;
    };
    let config = tools.config(plan);
    let (launch, sections) = match configure(search, &reply.plan, &folder, found, config.sections())
    {
        Ok(result) => result,
        Err(error) => {
            reply.send(Event::Failed(error));
            return;
        }
    };
    let started = LanguageServer::start(&link, &launch, &folder, ServerSettings::new(sections));
    let (server, events) = match started {
        Ok(started) => started,
        Err(error) => {
            reply.send(Event::Failed(format!("{}: {error}", plan.package)));
            return;
        }
    };
    let client = server.client.clone();
    if !reply.send(Event::Spawned(Box::new(server))) {
        return;
    }
    let roots = Arc::new(Roots::new(root));
    let root = folder;
    let task = reply.clone();
    let mut events = events;
    let start = reply.start;
    let work = async move {
        let reply = &task;
        let plan = &reply.plan.server;
        let initialized = LanguageServer::initialize(
            client.clone(),
            &link,
            std::slice::from_ref(&root),
            config.options,
        )
        .await;
        match initialized {
            Ok(capabilities) => {
                if !reply.send(Event::Ready {
                    pulls: capabilities.diagnostic_provider.is_some(),
                    roots: Arc::clone(&roots),
                }) {
                    return;
                }
            }
            Err(error) => {
                reply.send(Event::Failed(format!("{}: {error}", plan.package)));
                return;
            }
        }
        futures::future::poll_fn(|cx| {
            use std::task::Poll;
            for _ in 0..EVENTS_PER_FRAME {
                match events.poll_next_unpin(cx) {
                    Poll::Ready(Some(event)) => {
                        if !follow(&client, &roots, reply, event) {
                            return Poll::Ready(());
                        }
                    }
                    Poll::Ready(None) => return Poll::Ready(()),
                    Poll::Pending => return Poll::Pending,
                }
            }
            cx.waker().wake_by_ref();
            Poll::Pending
        })
        .await;
        reply.send(Event::Failed(format!("{} {STOPPED}", plan.package)));
    }
    .boxed();
    reply.send(Event::Pending(Pending {
        start,
        path: None,
        due: Instant::now(),
        work,
    }));
}

fn follow(client: &LspClient, roots: &Roots, reply: &Reply, event: ServerEvent) -> bool {
    match event {
        ServerEvent::Diagnostics(published) => roots.relative(&published.uri).is_none_or(|path| {
            reply.send(Event::Diagnostics {
                path,
                diagnostics: published.diagnostics,
            })
        }),
        ServerEvent::Choice(choice) => client.answer_choice(choice.id, None).is_ok(),
        ServerEvent::Input(input) => client.answer_input(input.id, None).is_ok(),
        ServerEvent::Conflicts(conflicts) => client.answer_conflicts(conflicts.id, false).is_ok(),
        ServerEvent::Stopped => false,
        ServerEvent::ApplyEdit(_) | ServerEvent::DiagnosticsRefresh | ServerEvent::Progress(_) => {
            true
        }
    }
}

pub(super) fn pull(
    client: LspClient,
    root: &Path,
    relative: &Path,
    reply: Reply,
) -> io::Result<()> {
    let uri = file_uri(&root.join(relative)).map_err(io::Error::other)?;
    let params = DocumentDiagnosticParams {
        text_document: TextDocumentIdentifier::new(uri),
        identifier: None,
        previous_result_id: None,
        work_done_progress_params: WorkDoneProgressParams::default(),
        partial_result_params: PartialResultParams::default(),
    };
    schedule_pull(client, params, relative.to_owned(), reply, PULL_ATTEMPTS);
    Ok(())
}

fn schedule_pull(
    client: LspClient,
    params: DocumentDiagnosticParams,
    relative: PathBuf,
    task: Reply,
    attempts: u32,
) {
    let reply = task.clone();
    let path = Some(relative.clone());
    let work = async move {
        match client.request::<DocumentDiagnosticRequest>(&params).await {
            Ok(report) => {
                if let Some(diagnostics) = adapter::pulled(report) {
                    task.send(Event::Diagnostics {
                        path: relative,
                        diagnostics,
                    });
                }
            }
            Err(_) if attempts > 1 => schedule_pull(client, params, relative, task, attempts - 1),
            Err(_) => {}
        }
    }
    .boxed();
    reply.send(Event::Pending(Pending {
        start: reply.start,
        path,
        due: Instant::now() + PULL_DELAY,
        work,
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::editor::language::LanguageServers;
    use futures::channel::oneshot;

    #[test]
    fn scheduled_work_waits_for_its_deadline_then_yields_until_a_reply() {
        let (send, receive) = oneshot::channel::<()>();
        let now = Instant::now();
        let (started, mut observed) = oneshot::channel();
        let mut pending = Pending {
            start: StartId::default(),
            path: None,
            due: now + PULL_DELAY,
            work: async move {
                assert!(started.send(()).is_ok());
                assert!(receive.await.is_ok());
            }
            .boxed(),
        };
        assert!(pending.waiting(now, Waker::noop()));
        assert_eq!(observed.try_recv(), Ok(None));
        let (wake, awoken) = std::sync::mpsc::channel();
        let waker = super::super::server_waker(Arc::new(move || {
            let _ = wake.send(());
        }));
        assert_eq!(pending.delay(now), Some(PULL_DELAY));
        assert!(pending.waiting(now + PULL_DELAY, &waker));
        assert!(awoken.try_recv().is_err());
        assert_eq!(observed.try_recv(), Ok(Some(())));
        assert!(send.send(()).is_ok());
        assert_eq!(awoken.try_recv(), Ok(()));
        assert!(!pending.waiting(now + PULL_DELAY, &waker));
    }

    #[test]
    fn leaving_a_project_cancels_delayed_work_before_it_starts() {
        let (send, receive) = oneshot::channel::<()>();
        let mut servers = LanguageServers::default();
        servers.pending.push(Pending {
            start: StartId::default(),
            path: Some("main.rs".into()),
            due: Instant::now() + PULL_DELAY,
            work: async move {
                let _ = send.send(());
            }
            .boxed(),
        });
        assert!(!servers.receive());
        servers.leave_project();
        assert_eq!(servers.pending.len(), 0);
        assert!(receive.now_or_never().is_some_and(|result| result.is_err()));
    }

    #[test]
    fn initialization_yields_until_the_local_server_replies(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use std::io::{pipe, BufReader, Write};
        use std::sync::mpsc::channel;

        let (reader, mut reply) = pipe()?;
        let (client, _events) = LspClient::over(
            BufReader::new(reader),
            io::sink(),
            ServerSettings::new(serde_json::json!({})),
        )?;
        let (send, received) = channel();
        let now = Instant::now();
        let mut pending = Pending {
            start: StartId::default(),
            path: None,
            due: now,
            work: async move {
                let folders = [std::env::temp_dir()];
                let initialized =
                    LanguageServer::initialize(client, &HostLink::Local, &folders, None).await;
                let _ = send.send(initialized);
            }
            .boxed(),
        };
        assert!(pending.waiting(now, Waker::noop()));
        assert!(received.try_recv().is_err());
        let body = r#"{"jsonrpc":"2.0","id":1,"result":{"capabilities":{"diagnosticProvider":{"interFileDependencies":false,"workspaceDiagnostics":false}}}}"#;
        write!(reply, "Content-Length: {}\r\n\r\n{body}", body.len())?;
        let deadline = Instant::now() + Duration::from_secs(3);
        while pending.waiting(Instant::now(), Waker::noop()) {
            if Instant::now() >= deadline {
                return Err("server did not answer initialize".into());
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert!(received.try_recv()??.diagnostic_provider.is_some());
        Ok(())
    }

    #[test]
    fn leaving_disconnects_a_server_that_is_still_starting() -> Result<(), String> {
        let tools = krad_extensions::LanguageTools::load(&std::env::temp_dir(), &[])
            .map_err(|error| error.to_string())?;
        let language = tools
            .catalog()
            .for_path(Path::new("main.rs"))
            .ok_or("missing Rust language")?;
        let plan = tools.plan(language).ok_or("missing Rust plan")?;
        let mut servers = LanguageServers::default();
        let reply = servers.reply(&plan.into(), StartId::default());
        servers.leave_project();
        assert!(!reply.send(Event::Failed("late reply".into())));
        Ok(())
    }

    #[test]
    #[cfg(unix)]
    fn python_handoff_uses_the_saved_interpreter_for_the_nested_project(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use crate::{features::editor::toolchains::Search, features::palette::TestProject};
        use std::{fs, path::Path};
        let dir = TestProject::new(
            "python-handoff",
            &[
                "project/pkg/file.py",
                "project/pkg/.venv/pyvenv.cfg",
                "project/pkg/.venv/bin/python",
                "project/pkg/setup.py",
                "project/pkg/venv/pyvenv.cfg",
                "project/pkg/venv/bin/python",
            ],
        )?;
        let root = dir.0.join("project").canonicalize()?;
        let search = Search {
            config: dir.0.clone(),
            tools: Arc::new(krad_extensions::LanguageTools::load(&dir.0, &[])?),
            timeout: Duration::from_secs(3),
        };
        let file = Path::new("pkg/file.py");
        let options = search.for_file(&root, file, None)?;
        let mut candidates = options
            .candidates
            .iter()
            .filter(|c| c.path().is_some_and(|p| p.starts_with(&root)));
        let first = candidates.next().ok_or("missing default environment")?;
        let chosen = candidates
            .next()
            .ok_or("missing second environment")?
            .clone();
        assert!(!first.is_same(&chosen));
        let interpreter = chosen.path().ok_or("missing path")?.to_owned();
        let mut view = krad_domain::ViewPreferences::default();
        view.toolchains.choose(options.scope.clone(), chosen);
        fs::write(
            krad_store::LayoutFile::View.path_in(&dir.0),
            serde_json::to_vec(&view)?,
        )?;
        let language = search
            .tools
            .catalog()
            .for_path(file)
            .ok_or("python missing")?;
        let plan = ServerPlan {
            server: search.tools.plan(language).ok_or("plan missing")?,
            scope: Some(options.scope),
        };
        let launch = krad_domain::ServerLaunch {
            program: "test".into(),
            args: vec![],
            env: vec![],
        };
        let (_, settings) = configure(
            &search,
            &plan,
            &root.join("pkg"),
            launch,
            serde_json::json!({}),
        )?;
        assert_eq!(
            settings["python"]["pythonPath"],
            serde_json::json!(interpreter)
        );
        Ok(())
    }
}
