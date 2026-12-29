use super::launch::{Failure, Launch, Program, Start, Started};
mod asks;
mod machines;
mod tools;
mod zones;

use super::*;
use crate::features::extension_view::ViewInput;
use krad_domain::{
    AppEvent, ExtensionSettingValue, ExtensionSource, Host as Machine, SessionId, TerminalId,
};
use krad_extensions::api::manifest::TitlebarSide;
use krad_extensions::api::view::ViewEvent;
use krad_extensions::inspect;
use krad_extensions::program::REQUEST_TIMEOUT;
use serde_json::{json, Value};
use std::io::{pipe, BufRead, BufReader, PipeReader, PipeWriter, Read, Write};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const PATIENCE: Duration = Duration::from_secs(10);
const PAUSE: Duration = Duration::from_millis(5);
const LENGTH: &str = "Content-Length: ";
const MANIFEST: &str = r#"
id = "presence"
name = "Presence"
version = "0.1.0"
api = "1.2"
activation = ["startup"]

[program]
placement = "app"
runtime = "node"
args = ["main.js"]

[[contributes.command]]
id = "toggle"
title = "Presence: Toggle"

[[contributes.titlebar_item]]
id = "presence"
title = "Presence"
icon = "plug"
side = "right"
command = "toggle"

[[contributes.setting]]
key = "compact"
title = "Compact"
type = "toggle"
default = false

[[contributes.secret]]
name = "token"
title = "Token"
"#;

struct Fake {
    from_app: BufReader<PipeReader>,
    to_app: PipeWriter,
}

impl Fake {
    fn read(&mut self) -> Result<Value, Box<dyn std::error::Error>> {
        let mut length = 0;
        loop {
            let mut line = String::new();
            if self.from_app.read_line(&mut line)? == 0 {
                return Err("the app closed its pipe".into());
            }
            if line.trim().is_empty() {
                break;
            }
            if let Some(bytes) = line.trim().strip_prefix(LENGTH) {
                length = bytes.parse()?;
            }
        }
        let mut body = vec![0; length];
        self.from_app.read_exact(&mut body)?;
        Ok(serde_json::from_slice(&body)?)
    }

    fn read_method(&mut self, method: &str) -> Result<Value, Box<dyn std::error::Error>> {
        loop {
            let message = self.read()?;
            if message["method"] == method {
                return Ok(message);
            }
        }
    }

    fn read_answer(&mut self, id: i64) -> Result<Value, Box<dyn std::error::Error>> {
        loop {
            let message = self.read()?;
            if message["id"] == id && message.get("method").is_none() {
                return Ok(message);
            }
        }
    }

    fn send(&mut self, mut message: Value) -> TestResult {
        message["jsonrpc"] = json!("2.0");
        let body = serde_json::to_vec(&message)?;
        write!(self.to_app, "{LENGTH}{}\r\n\r\n", body.len())?;
        self.to_app.write_all(&body)?;
        Ok(self.to_app.flush()?)
    }

    fn initialize(&mut self) -> Result<Value, Box<dyn std::error::Error>> {
        let asked = self.read_method("initialize")?;
        self.send(json!({"id": asked["id"], "result": {"features": []}}))?;
        self.read_method("initialized")?;
        Ok(asked["params"].clone())
    }

    fn ask(&mut self, id: i64, method: &str, params: &Value) -> TestResult {
        self.send(json!({"id": id, "method": method, "params": params}))
    }

    fn tell(&mut self, method: &str, params: &Value) -> TestResult {
        self.send(json!({"method": method, "params": params}))
    }
}

struct FakeStart {
    programs: Mutex<Sender<Fake>>,
    missing: Mutex<Option<krad_domain::ServerRuntimeId>>,
}

impl Start for FakeStart {
    fn start(&self, _: Launch) -> Result<Started, Failure> {
        let missing = self.missing.lock().map_err(|e| e.to_string())?.clone();
        if let Some(runtime) = missing {
            return Err(Failure {
                message: format!("{runtime} is needed but was not found."),
                runtime: Some(runtime),
            });
        }
        let fail = |error: std::io::Error| Failure::from(error.to_string());
        let (app_reads, program_writes) = pipe().map_err(fail)?;
        let (program_reads, app_writes) = pipe().map_err(fail)?;
        let (connection, events) =
            ProgramConnection::over(BufReader::new(app_reads), app_writes, REQUEST_TIMEOUT)
                .map_err(|error| error.to_string())?;
        let program = Fake {
            from_app: BufReader::new(program_reads),
            to_app: program_writes,
        };
        self.programs
            .lock()
            .map_err(|error| error.to_string())?
            .send(program)
            .map_err(|error| error.to_string())?;
        Ok(Started {
            program: Program {
                connection,
                started: Instant::now(),
                process: None,
            },
            events,
            folder: PathBuf::from("/extensions/presence"),
        })
    }

    fn install(&self, _: Launch, _: &krad_domain::ServerRuntimeId) -> Result<(), Failure> {
        *self.missing.lock().map_err(|error| error.to_string())? = None;
        Ok(())
    }
}

struct Rig {
    host: Host,
    world: World,
    programs: Receiver<Fake>,
    starter: Arc<FakeStart>,
    dir: PathBuf,
    entry: ExtensionEntry,
    effects: Vec<Effect>,
    skipped: Duration,
}

impl Drop for Rig {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.dir).unwrap_or_default();
    }
}

fn place(name: &str, host: Machine) -> Place {
    Place {
        name: EnvironmentName::new(name.to_owned()),
        title: name.to_owned(),
        host,
        is_ready: true,
        groups: vec![GroupInfo {
            id: "1".into(),
            name: "api".into(),
            root: PathBuf::from("/code/api"),
        }],
        tabs: Vec::new(),
        terminals: Vec::new(),
        sessions: vec![SessionPlace {
            session: Some(SessionId(4)),
            panes: vec![TerminalId(7)],
            root: PathBuf::from("/code/api"),
        }],
        shown: ShownExtensionViews::default(),
    }
}

impl Rig {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        Self::with(MANIFEST)
    }

    fn with(manifest: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("krad-host-{}", krad_domain::new_uuid()));
        let folder = dir.join("presence");
        std::fs::create_dir_all(&folder)?;
        std::fs::write(folder.join("extension.toml"), manifest)?;
        std::fs::write(folder.join("main.js"), "first")?;
        let mut entry = ExtensionEntry {
            id: "presence".parse()?,
            source: ExtensionSource::Folder(folder),
            enabled: true,
            trusted: None,
        };
        entry.trusted = Some(inspect(&dir, entry.clone())?.fingerprint);
        let (sender, programs) = channel();
        let starter = Arc::new(FakeStart {
            programs: Mutex::new(sender),
            missing: Mutex::new(None),
        });
        let mut host = Host::with(Arc::clone(&starter) as Arc<dyn Start>, Secrets::in_memory());
        host.settle(&dir, None);
        let rig = Self {
            host,
            world: World {
                active: Some(EnvironmentName::new("main".into())),
                places: vec![place("main", Machine::Local)],
                active_root: None,
                active_file: None,
            },
            programs,
            starter,
            dir,
            entry,
            effects: Vec::new(),
            skipped: Duration::ZERO,
        };
        Ok(rig)
    }

    fn configure(&mut self, entries: Vec<ExtensionEntry>) {
        self.host.change(Change::Settings {
            entries,
            runtimes: ServerRuntimePaths::default(),
            tools: ToolSettings::default(),
        });
    }

    fn poll(&mut self) {
        if self.host.is_idle() {
            return;
        }
        let now = Instant::now() + self.skipped;
        self.host.poll(now, self.world.clone(), &|_| None);
        self.effects.extend(self.host.take_effects());
    }

    fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) -> TestResult {
        let deadline = Instant::now() + PATIENCE;
        while !done(self) {
            if Instant::now() > deadline {
                let phases = self.phases();
                return Err(format!("waited too long for {what}: {phases:?}").into());
            }
            self.poll();
            std::thread::sleep(PAUSE);
        }
        Ok(())
    }

    fn program(&mut self) -> Result<Fake, Box<dyn std::error::Error>> {
        let deadline = Instant::now() + PATIENCE;
        loop {
            self.poll();
            if let Ok(program) = self.programs.recv_timeout(PAUSE) {
                return Ok(program);
            }
            if Instant::now() > deadline {
                return Err("no program was started".into());
            }
        }
    }

    fn phases(&self) -> Vec<Phase> {
        let status = self.host.status(&self.entry.id);
        let phases = status.activities.into_iter();
        phases.map(|activity| activity.phase).collect()
    }

    fn running(&mut self) -> Result<Fake, Box<dyn std::error::Error>> {
        self.configure(vec![self.entry.clone()]);
        let mut program = self.program()?;
        let initialized = std::thread::spawn(move || {
            let params = program.initialize().map_err(|error| error.to_string());
            params.map(|_| program)
        });
        self.until("the program to run", |rig| rig.phases() == [Phase::Running])?;
        Ok(initialized.join().map_err(|_| "the program panicked")??)
    }

    fn toggle(&self) -> Result<QualifiedCommand, Box<dyn std::error::Error>> {
        Ok(QualifiedCommand {
            extension: self.entry.id.clone(),
            command: "toggle".parse()?,
        })
    }

    fn toasts(&self) -> Vec<&str> {
        let effects = self.effects.iter();
        effects
            .filter_map(|effect| match effect {
                Effect::Toast { message, .. } => Some(message.as_str()),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn a_command_given_while_starting_runs_once_the_program_is_ready() -> TestResult {
    let mut rig = Rig::new()?;
    rig.configure(vec![rig.entry.clone()]);
    let mut program = rig.program()?;
    let command = rig.toggle()?;
    assert_eq!(rig.host.run_command(command, None), Ok(()));
    let answered = std::thread::spawn(move || {
        let params = program.initialize().map_err(|error| error.to_string())?;
        let ran = program
            .read_method("command/execute")
            .map_err(|error| error.to_string())?;
        Ok::<_, String>((params, ran))
    });
    rig.until("the command to run", |_| answered.is_finished())?;
    let (params, ran) = answered.join().map_err(|_| "the program panicked")??;
    assert_eq!(params["placement"], "app");
    assert_eq!(params["api"], "1.3");
    assert_eq!(params["extension_folder"], "/extensions/presence");
    assert_eq!(ran["params"]["command"], "toggle");
    Ok(())
}

#[test]
fn a_program_reads_its_workspace_its_values_and_its_own_secrets_only() -> TestResult {
    let mut rig = Rig::new()?;
    rig.world.active_file = Some(PathBuf::from("/code/api/main.rs"));
    let mut program = rig.running()?;
    program.ask(1, "workspace/context", &Value::Null)?;
    program.ask(2, "settings/get", &Value::Null)?;
    program.ask(3, "secret/get", &json!({"name": "token"}))?;
    program.ask(4, "secret/get", &json!({"name": "password"}))?;
    program.ask(5, "view/open", &json!({"view": {"view": "main"}}))?;
    let answers = std::thread::spawn(move || {
        (1..=5)
            .map(|_| program.read().map_err(|error| error.to_string()))
            .collect::<Result<Vec<Value>, String>>()
    });
    rig.until("the answers", |_| answers.is_finished())?;
    let answers = answers.join().map_err(|_| "the program panicked")??;
    let of = |id: i64| answers.iter().find(|answer| answer["id"] == id);
    let context = of(1).ok_or("no context")?;
    assert_eq!(context["result"]["environment"]["id"], "main");
    assert_eq!(context["result"]["groups"][0]["root"], "/code/api");
    assert_eq!(context["result"]["active_file"], "/code/api/main.rs");
    assert_eq!(of(2).ok_or("no values")?["result"]["compact"], false);
    assert!(of(3).ok_or("no secret")?["result"].is_null());
    assert!(of(4).ok_or("no refusal")?["error"].is_object());
    assert!(of(5).ok_or("no refusal")?["error"].is_object());
    Ok(())
}

#[test]
fn its_button_takes_the_state_the_program_sends_and_loses_it_when_disabled() -> TestResult {
    let mut rig = Rig::new()?;
    let mut program = rig.running()?;
    let titles = |rig: &Rig| -> Vec<String> {
        let buttons = rig.host.buttons(TitlebarSide::Right).into_iter();
        buttons.map(|button| button.title).collect()
    };
    assert_eq!(titles(&rig), ["Presence"]);
    program.tell("titlebar/set", &json!({"item": "other", "title": "No"}))?;
    program.tell(
        "titlebar/set",
        &json!({"item": "presence", "title": "Paused"}),
    )?;
    rig.until("the new title", |rig| titles(rig) == ["Paused"])?;
    rig.entry.enabled = false;
    rig.configure(vec![rig.entry.clone()]);
    rig.until("the button to go", |rig| titles(rig).is_empty())?;
    assert_eq!(rig.phases(), []);
    Ok(())
}

#[test]
fn a_program_that_keeps_stopping_waits_longer_and_is_then_left_failed() -> TestResult {
    let mut rig = Rig::new()?;
    drop(rig.running()?);
    for _ in krad_extensions::program::RESTART_DELAYS {
        rig.until("a pause", |rig| rig.phases() == [Phase::Restarting])?;
        assert!(rig.host.due(Instant::now() + rig.skipped).is_some());
        rig.skipped += Duration::from_secs(20);
        drop(rig.program()?);
    }
    rig.until("it to be left failed", |rig| {
        matches!(rig.phases().as_slice(), [Phase::Failed { .. }])
    })?;
    assert_eq!(rig.toasts().len(), 1);
    let id = rig.entry.id.clone();
    rig.host.retry(&id);
    rig.program()?;
    Ok(())
}

#[test]
fn a_missing_runtime_is_offered_and_the_program_starts_once_installed() -> TestResult {
    let mut rig = Rig::new()?;
    *rig.starter
        .missing
        .lock()
        .map_err(|error| error.to_string())? = Some(krad_domain::ServerRuntimeId::new("node"));
    rig.configure(vec![rig.entry.clone()]);
    rig.until("the offer", |rig| {
        matches!(
            rig.phases().as_slice(),
            [Phase::Failed {
                can_install: true,
                ..
            }]
        )
    })?;
    let id = rig.entry.id.clone();
    rig.host.install_runtime(&id);
    rig.program()?;
    Ok(())
}

#[test]
fn files_changed_after_they_were_trusted_never_run() -> TestResult {
    let mut rig = Rig::new()?;
    std::fs::write(rig.dir.join("presence").join("main.js"), "second")?;
    rig.configure(vec![rig.entry.clone()]);
    rig.until("the problem", |rig| {
        rig.host.status(&rig.entry.id).problem.is_some()
    })?;
    assert!(rig.programs.try_recv().is_err());
    assert_eq!(rig.host.commands(), []);
    Ok(())
}

#[test]
fn files_that_changed_are_announced_once_until_they_are_trusted_again() -> TestResult {
    let mut rig = Rig::new()?;
    let code = rig.dir.join("presence").join("main.js");
    std::fs::write(&code, "second")?;
    rig.configure(vec![rig.entry.clone()]);
    rig.until("the notice", |rig| rig.toasts().len() == 1)?;
    assert!(matches!(
        rig.effects.as_slice(),
        [Effect::Toast { extension, tone: Tone::Warning, .. }] if extension == "Presence"
    ));
    let mut other = rig.entry.clone();
    other.id = "other".parse()?;
    other.enabled = false;
    rig.configure(vec![rig.entry.clone(), other]);
    rig.until("the files to be read again", |rig| {
        rig.host.load == 2 && rig.host.loaded == 2
    })?;
    assert_eq!(rig.toasts().len(), 1);
    rig.entry.trusted = Some(inspect(&rig.dir, rig.entry.clone())?.fingerprint);
    rig.configure(vec![rig.entry.clone()]);
    rig.program()?;
    std::fs::write(&code, "third")?;
    rig.host.is_stale = true;
    rig.until("the second notice", |rig| rig.toasts().len() == 2)?;
    Ok(())
}

#[test]
fn a_program_hears_what_it_asked_for_and_what_changes_around_it() -> TestResult {
    let mut rig = Rig::new()?;
    let mut program = rig.running()?;
    let terminal = TerminalId(7);
    let started = |event| {
        Change::AppEvent(Box::new(EventRecord::new(
            std::time::SystemTime::UNIX_EPOCH,
            EnvironmentName::new("main".into()),
            None,
            event,
        )))
    };
    rig.host.change(started(AppEvent::GitChanged));
    program.ask(
        1,
        "events/subscribe",
        &json!({"kinds": ["agent_waiting", "ci_failed"]}),
    )?;
    rig.until("the subscription", |rig| {
        rig.effects.contains(&Effect::WatchCodeHosts(true))
    })?;
    rig.host.change(started(AppEvent::GitChanged));
    rig.host
        .change(started(AppEvent::AgentWaiting { terminal }));
    rig.world.active_file = Some(PathBuf::from("/code/api/main.rs"));
    rig.poll();
    let mut values = ExtensionSettings::default();
    values.set(
        &rig.entry.id,
        "compact",
        ExtensionSettingValue::Toggle(true),
    );
    rig.host.replace_values(values.clone());
    rig.host.replace_values(values);
    rig.host.file_saved(Path::new("/code/api/main.rs"));
    assert_eq!(program.read()?["id"], 1);
    let waiting = program.read()?;
    assert_eq!(waiting["params"]["event"]["kind"], "agent_waiting");
    assert_eq!(program.read()?["params"]["kind"], "active_file_changed");
    assert_eq!(program.read()?["params"]["compact"], true);
    assert_eq!(program.read()?["params"]["kind"], "file_saved");
    Ok(())
}

#[test]
fn a_program_older_than_wsl_hears_of_no_environment_it_could_not_read() -> TestResult {
    let mut rig = Rig::new()?;
    let host: Machine = serde_json::from_value(json!({"kind": "wsl", "distro": "Ubuntu"}))?;
    rig.world.places = vec![place("main", host.clone())];
    let mut program = rig.running()?;
    rig.world.places.push(place("other", host.clone()));
    rig.world.active = Some(EnvironmentName::new("other".into()));
    rig.poll();
    program.ask(1, "workspace/context", &Value::Null)?;
    rig.until("nothing", |_| true)?;
    let answers = std::thread::spawn(move || {
        let groups = program.read().map_err(|error| error.to_string())?;
        let context = program.read_answer(1).map_err(|error| error.to_string())?;
        Ok::<_, String>((groups, context))
    });
    rig.until("the context", |_| answers.is_finished())?;
    let (groups, context) = answers.join().map_err(|_| "the program panicked")??;
    assert_eq!(groups["params"]["kind"], "groups_changed");
    assert!(context["result"]["environment"].is_null());
    assert_eq!(context["result"]["groups"][0]["name"], "api");
    let newer = krad_extensions::api::ApiVersion::new(1, 3);
    let info = wire::environment_info(&place("main", host), newer);
    let wire = serde_json::to_value(info)?;
    assert_eq!(wire["host"], json!({"kind": "wsl", "distro": "Ubuntu"}));
    Ok(())
}

#[test]
fn a_program_of_an_environment_stops_with_it_and_starts_when_it_returns() -> TestResult {
    let manifest = MANIFEST
        .replace("placement = \"app\"", "placement = \"environment\"")
        .replace("\"startup\"", "\"environment_opened\"");
    let mut rig = Rig::with(&manifest)?;
    drop(rig.running()?);
    let mut rig = Rig::with(&manifest)?;
    let _program = rig.running()?;
    rig.world.places[0].is_ready = false;
    rig.until("it to stop", |rig| rig.phases().is_empty())?;
    let command = rig.toggle()?;
    assert_eq!(rig.host.run_command(command, None), Err(NOT_CONNECTED));
    rig.world.places[0].is_ready = true;
    rig.program()?;
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_real_program_starts_logs_and_ends_with_the_app() -> TestResult {
    use std::os::unix::fs::PermissionsExt as _;
    const SCRIPT: &str = "#!/bin/sh\necho started >&2\nread -r _\nbody='{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"features\":[]}}'\nprintf 'Content-Length: %s\\r\\n\\r\\n%s' \"${#body}\" \"$body\"\nwhile read -r _; do :; done\n";
    let launch = "[[program.binary]]\ntargets = [\"darwin\", \"linux\"]\npath = \"bin/presence\"";
    let manifest = MANIFEST.replace("runtime = \"node\"\nargs = [\"main.js\"]", launch);
    let mut rig = Rig::with(&manifest)?;
    let bin = rig.dir.join("presence").join("bin");
    std::fs::create_dir_all(&bin)?;
    std::fs::write(bin.join("presence"), SCRIPT)?;
    std::fs::set_permissions(bin.join("presence"), std::fs::Permissions::from_mode(0o755))?;
    rig.entry.trusted = Some(inspect(&rig.dir, rig.entry.clone())?.fingerprint);
    rig.host.starter = Arc::new(Programs);
    rig.configure(vec![rig.entry.clone()]);
    rig.until("the program to run", |rig| rig.phases() == [Phase::Running])?;
    rig.until("its log", |rig| {
        rig.host.status(&rig.entry.id).log == ["started"]
    })?;
    let programs = rig.host.shut_down();
    assert_eq!(programs.len(), 1);
    drop(programs);
    Ok(())
}

fn with_popover() -> String {
    format!(
        r#"{MANIFEST}
[[contributes.titlebar_item]]
id = "player"
title = "Player"
icon = "play"
side = "right"
view = "player"

[[contributes.view]]
id = "player"
title = "Player"
zone = "popover"
icon = "play"
"#
    )
}

fn player() -> Result<ItemId, Box<dyn std::error::Error>> {
    Ok(ItemId {
        extension: "presence".parse()?,
        item: "player".parse()?,
    })
}

fn words(text: &str) -> Value {
    json!({"key": "root", "type": "text", "text": text})
}

fn body(rig: &Rig) -> String {
    match rig.host.popover().map(|open| open.content) {
        None => "closed".to_owned(),
        Some(Content::Loading) => "loading".to_owned(),
        Some(Content::Shown(view)) => format!("shown {}", view.root_text()),
        Some(Content::Failed(problem)) => format!("failed {problem}"),
    }
}

#[test]
fn a_button_opens_its_view_and_keeps_the_changes_sent_while_it_loads() -> TestResult {
    let mut rig = Rig::with(&with_popover())?;
    let mut program = rig.running()?;
    rig.host.press(&player()?)?;
    assert_eq!(body(&rig), "loading");
    let asked = program.read_method("view/render")?;
    assert_eq!(asked["params"]["view"], "player");
    let patch = |text: &str| {
        let patches = json!([{"op": "replace", "node": words(text)}]);
        json!({"view": "player", "patches": patches})
    };
    program.tell("view/patch", &patch("newer"))?;
    program.tell(
        "titlebar/set",
        &json!({"item": "presence", "title": "Sent"}),
    )?;
    rig.until("the change to arrive", |rig| {
        let buttons = rig.host.buttons(TitlebarSide::Right);
        buttons.iter().any(|button| button.title == "Sent")
    })?;
    program.send(json!({"id": asked["id"], "result": words("older")}))?;
    rig.until("the view", |rig| body(rig) == "shown newer")?;
    program.tell("view/patch", &patch("newest"))?;
    rig.until("the last change", |rig| body(rig) == "shown newest")?;
    let action = "next".parse()?;
    let id = rig.host.shown_popover().ok_or("no popover")?;
    rig.host
        .take_input(id, ViewInput::Send(ViewEvent::Click { action }));
    let event = program.read_method("view/event")?;
    assert_eq!(event["params"]["view"], "player");
    assert_eq!(event["params"]["event"]["action"], "next");
    rig.host.press(&player()?)?;
    assert_eq!(body(&rig), "closed");
    let closed = program.read_method("view/closed")?;
    assert_eq!(closed["params"]["view"], "player");
    Ok(())
}

#[test]
fn a_program_opens_its_popover_only_under_a_button_on_screen() -> TestResult {
    let mut rig = Rig::with(&with_popover())?;
    let mut program = rig.running()?;
    program.ask(1, "view/open", &json!({"view": "player"}))?;
    rig.until("the view to open", |rig| body(rig) == "loading")?;
    assert!(program.read_method("view/render")?["id"].is_number());
    program.tell("titlebar/set", &json!({"item": "player", "hidden": true}))?;
    rig.until("the view to close", |rig| body(rig) == "closed")?;
    program.read_method("view/closed")?;
    program.ask(2, "view/open", &json!({"view": "player"}))?;
    let refused = std::thread::spawn(move || {
        let answer = program.read_answer(2).map_err(|error| error.to_string());
        answer.map(|answer| answer["error"].is_object())
    });
    rig.until("the refusal", |_| refused.is_finished())?;
    assert!(refused.join().map_err(|_| "the program panicked")??);
    assert_eq!(body(&rig), "closed");
    Ok(())
}

#[test]
fn an_open_view_says_its_program_stopped_and_is_drawn_again_once_it_returns() -> TestResult {
    let mut rig = Rig::with(&with_popover())?;
    let mut program = rig.running()?;
    rig.host.press(&player()?)?;
    let asked = program.read_method("view/render")?;
    program.send(json!({"id": asked["id"], "result": words("first")}))?;
    rig.until("the view", |rig| body(rig) == "shown first")?;
    drop(program);
    rig.until("the notice", |rig| body(rig).starts_with("failed"))?;
    rig.skipped += Duration::from_secs(20);
    let mut program = rig.program()?;
    let answered = std::thread::spawn(move || {
        let mut answer = || -> TestResult {
            program.initialize()?;
            let asked = program.read_method("view/render")?;
            program.send(json!({"id": asked["id"], "result": words("second")}))
        };
        let sent = answer().map_err(|error| error.to_string());
        sent.map(|()| program)
    });
    rig.until("the view again", |rig| body(rig) == "shown second")?;
    answered.join().map_err(|_| "the program panicked")??;
    Ok(())
}

#[test]
fn a_program_runs_commands_in_its_own_environment_after_a_switch() -> TestResult {
    let manifest = MANIFEST
        .replace(
            "placement = \"app\"",
            "placement = \"environment\"\npermissions = [\"run_commands\"]",
        )
        .replace("\"startup\"", "\"environment_opened\"");
    let mut rig = Rig::with(&manifest)?;
    let mut program = rig.running()?;
    rig.world.places.push(place("other", Machine::Local));
    rig.world.active = Some(EnvironmentName::new("other".into()));
    rig.poll();
    program.ask(1, "command/run", &json!({"command": rig.toggle()?}))?;
    let executed = std::thread::spawn(move || {
        program
            .read_method("command/execute")
            .map_err(|error| error.to_string())
    });
    rig.until("the command in the caller's environment", |_| {
        executed.is_finished()
    })?;
    let ran = executed.join().map_err(|_| "the program panicked")??;
    assert_eq!(ran["params"]["command"], "toggle");
    Ok(())
}
