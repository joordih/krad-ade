mod connection;
mod input;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cef::{CefString, ImplBrowser, ImplBrowserHost, ImplFrame, PaintElementType, Settings, sys};
use krad_artifacts::wire::{EngineMsg, HostMsg, Sight, TabId, Viewport};
use objc2::rc::autoreleasepool;

use crate::browser_app::EngineApp;
use crate::files::Files;
use crate::isolation::{self, Grant};
use crate::tab::{self, Shared, Tab, locked};
use crate::{mac_app, mach_tx, note};

const MAX_DRAIN: usize = 64;
const BUSY_PUMP: Duration = Duration::from_millis(100);
const IDLE_PUMP: Duration = Duration::from_secs(1);
const CLOSE_LIMIT: Duration = Duration::from_secs(3);
const CLOSE_POLL: Duration = Duration::from_millis(5);
const SHOWN_FPS: i32 = 60;
const HIDDEN_FPS: i32 = 1;
const SOCKET_ARGUMENT: &str = "--socket";
const CEF_FOLDER_ARGUMENT: &str = "--print-cef-dir";
const LOG_FILE: &str = "debug.log";
const NOT_ISOLATED: &str = "the page could not be isolated";
const NOT_CREATED: &str = "the page could not be created";

pub enum Event {
    Host(HostMsg),
    HostGone,
    Pump(Duration),
    ContextReady(TabId),
    ContextFailed(TabId),
    FrameLost(TabId),
    TabClosed(TabId),
}

struct Engine {
    tabs: HashMap<TabId, Tab>,
    closing: Vec<Tab>,
    files: Arc<Files>,
    frame_port: Arc<AtomicU32>,
    out: Sender<EngineMsg>,
    events: Sender<Event>,
    lost: Vec<TabId>,
}

struct TemporaryFiles {
    profile: PathBuf,
    socket: PathBuf,
}

impl Drop for TemporaryFiles {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.profile));
        drop(std::fs::remove_file(&self.socket));
    }
}

pub fn run() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.as_slice() {
        [flag] if flag == CEF_FOLDER_ARGUMENT => {
            use std::io::Write as _;
            match writeln!(std::io::stdout(), "{}", env!("KRAD_CEF_DIR")) {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            }
        }
        [flag, socket] if flag == SOCKET_ARGUMENT => match serve(Path::new(socket)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                note(&error);
                ExitCode::FAILURE
            }
        },
        _ => {
            note("usage: krad-artifact-engine --socket PATH");
            ExitCode::FAILURE
        }
    }
}

fn serve(socket: &Path) -> Result<(), String> {
    let (events, inbox) = mpsc::channel();
    let (out, outbox) = mpsc::channel();
    connection::accept(socket, events.clone(), outbox).map_err(|error| error.to_string())?;
    let profile = std::env::temp_dir().join(format!("krad-artifacts-{}", std::process::id()));
    std::fs::create_dir_all(&profile).map_err(|error| error.to_string())?;
    let temporary = TemporaryFiles {
        profile: profile.canonicalize().map_err(|error| error.to_string())?,
        socket: socket.to_owned(),
    };
    autoreleasepool(|_| paint(&temporary.profile, &events, &inbox, &out))
}

fn paint(
    profile: &Path,
    events: &Sender<Event>,
    inbox: &Receiver<Event>,
    out: &Sender<EngineMsg>,
) -> Result<(), String> {
    if !mac_app::ensure_ns_application() {
        return Err("the application object could not be created".to_owned());
    }
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let loader = cef::library_loader::LibraryLoader::new(&program, false);
    if !loader.load() {
        return Err("CEF did not load".to_owned());
    }
    cef::api_hash(sys::CEF_API_VERSION_LAST, 0);
    let settings = Settings {
        windowless_rendering_enabled: 1,
        external_message_pump: 1,
        no_sandbox: 0,
        root_cache_path: CefString::from(profile.to_string_lossy().as_ref()),
        log_file: CefString::from(profile.join(LOG_FILE).to_string_lossy().as_ref()),
        log_severity: sys::cef_log_severity_t::LOGSEVERITY_WARNING.into(),
        ..Default::default()
    };
    let arguments = cef::args::Args::new();
    let mut app = EngineApp::new(events.clone());
    let started = cef::initialize(
        Some(arguments.as_main_args()),
        Some(&settings),
        Some(&mut app),
        std::ptr::null_mut(),
    );
    if started != 1 {
        return Err("CEF did not start".to_owned());
    }
    tab::say(
        out,
        EngineMsg::Ready {
            chromium: sys::CHROME_VERSION_MAJOR,
        },
    );
    let mut engine = Engine {
        tabs: HashMap::new(),
        closing: Vec::new(),
        files: Arc::default(),
        frame_port: Arc::default(),
        out: out.clone(),
        events: events.clone(),
        lost: Vec::new(),
    };
    engine.pump(inbox);
    engine.close_all(inbox);
    drop(engine);
    cef::shutdown();
    Ok(())
}

impl Engine {
    fn pump(&mut self, inbox: &Receiver<Event>) {
        let mut due = Some(Instant::now());
        let mut last = Instant::now();
        loop {
            for _ in 0..MAX_DRAIN {
                let Ok(event) = inbox.try_recv() else { break };
                if !autoreleasepool(|_| self.on(event, &mut due)) {
                    return;
                }
            }
            let longest = if self.tabs.values().any(|tab| tab.shared.is_shown()) {
                BUSY_PUMP
            } else {
                IDLE_PUMP
            };
            let now = Instant::now();
            if due.is_some_and(|due| due <= now) || now.duration_since(last) >= longest {
                due = None;
                last = now;
                autoreleasepool(|_| cef::do_message_loop_work());
            }
            autoreleasepool(|_| mac_app::drain_run_loop(MAX_DRAIN));
            self.repaint_lost();
            let limit = last + longest;
            let wake = due.map_or(limit, |due| due.min(limit));
            match inbox.recv_timeout(wake.saturating_duration_since(Instant::now())) {
                Ok(event) => {
                    if !autoreleasepool(|_| self.on(event, &mut due)) {
                        return;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn repaint_lost(&mut self) {
        for id in std::mem::take(&mut self.lost) {
            if let Some(tab) = self.tabs.get(&id) {
                tab.host.invalidate(PaintElementType::VIEW);
            }
        }
    }

    fn close_all(&mut self, inbox: &Receiver<Event>) {
        let ids: Vec<TabId> = self.tabs.keys().copied().collect();
        for id in ids {
            self.close(id);
        }
        let limit = Instant::now() + CLOSE_LIMIT;
        while !self.closing.is_empty() && Instant::now() < limit {
            autoreleasepool(|_| cef::do_message_loop_work());
            while let Ok(event) = inbox.try_recv() {
                if let Event::TabClosed(id) = event {
                    self.closed(id);
                }
            }
            std::thread::sleep(CLOSE_POLL);
        }
    }

    fn on(&mut self, event: Event, due: &mut Option<Instant>) -> bool {
        match event {
            Event::Host(HostMsg::Shutdown) | Event::HostGone => return false,
            Event::Host(message) => {
                self.handle(message);
                *due = Some(Instant::now());
            }
            Event::Pump(delay) => {
                let at = Instant::now() + delay;
                *due = Some(due.map_or(at, |due| due.min(at)));
            }
            Event::ContextReady(id) => self.load(id),
            Event::ContextFailed(id) => self.fail(id, NOT_ISOLATED),
            Event::FrameLost(id) => self.lost.push(id),
            Event::TabClosed(id) => self.closed(id),
        }
        true
    }

    fn load(&self, id: TabId) {
        let Some(tab) = self.tabs.get(&id) else {
            return;
        };
        if let Some(frame) = tab.browser.main_frame() {
            let url = format!("{}/{}", tab.shared.grant.origin, tab.entry);
            frame.load_url(Some(&CefString::from(url.as_str())));
        }
    }

    fn fail(&mut self, tab: TabId, reason: &str) {
        tab::say(
            &self.out,
            EngineMsg::Failed {
                tab,
                reason: reason.to_owned(),
            },
        );
        self.close(tab);
    }

    fn close(&mut self, id: TabId) {
        let Some(tab) = self.tabs.remove(&id) else {
            return;
        };
        tab.shared.grant.revoke();
        tab.shared.shown.store(false, Ordering::Release);
        tab.host.close_browser(1);
        self.closing.push(tab);
    }

    fn closed(&mut self, tab: TabId) {
        self.closing
            .retain(|closing| closing.shared.grant.tab != tab);
        self.files.forget(tab);
        tab::say(&self.out, EngineMsg::Closed { tab });
    }

    fn open(&mut self, id: TabId, viewport: Viewport, entry: String) {
        let Ok(grant) = Grant::new(id, self.out.clone()) else {
            return self.fail(id, NOT_ISOLATED);
        };
        let Some(context) = isolation::context(&grant, &self.files, &self.events) else {
            return self.fail(id, NOT_ISOLATED);
        };
        let shared = Shared {
            grant,
            viewport: Arc::new(Mutex::new(viewport)),
            shown: Arc::new(AtomicBool::new(true)),
            started: Arc::new(AtomicBool::new(false)),
            frame_port: Arc::clone(&self.frame_port),
            frames: Arc::new(AtomicU64::new(0)),
            events: self.events.clone(),
        };
        match tab::create(shared, context, entry, SHOWN_FPS) {
            Some(tab) => {
                self.tabs.insert(id, tab);
            }
            None => self.fail(id, NOT_CREATED),
        }
    }

    fn resize(&self, id: TabId, viewport: Viewport) {
        let Some(tab) = self.tabs.get(&id) else {
            return;
        };
        let before = std::mem::replace(&mut *locked(&tab.shared.viewport), viewport);
        if (before.scale - viewport.scale).abs() > f32::EPSILON {
            tab.host.notify_screen_info_changed();
        }
        tab.host.was_resized();
    }

    fn show(&self, id: TabId, sight: Sight) {
        let Some(tab) = self.tabs.get(&id) else {
            return;
        };
        let shown = sight == Sight::Shown;
        tab.shared.shown.store(shown, Ordering::Release);
        tab.host
            .set_windowless_frame_rate(if shown { SHOWN_FPS } else { HIDDEN_FPS });
        tab.host.was_hidden(i32::from(!shown));
        if shown {
            tab.host.was_resized();
            tab.host.invalidate(PaintElementType::VIEW);
        }
    }

    fn handle(&mut self, message: HostMsg) {
        match message {
            HostMsg::Hello { frames } => {
                let port = mach_tx::lookup(&frames);
                if port.is_none() {
                    note("the app has no frame port");
                }
                self.frame_port
                    .store(port.unwrap_or_default(), Ordering::Relaxed);
            }
            HostMsg::Open {
                tab,
                viewport,
                entry,
            } => self.open(tab, viewport, entry),
            HostMsg::Close { tab } => self.close(tab),
            HostMsg::Resize { tab, viewport } => self.resize(tab, viewport),
            HostMsg::Show { tab, sight } => self.show(tab, sight),
            HostMsg::File { request, file } => self.files.answer(request, file),
            HostMsg::Shutdown => {}
            input => self.take_input(input),
        }
    }
}
