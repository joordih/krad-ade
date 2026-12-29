mod persistence;
mod theme;
use super::*;
use krad_domain::{new_uuid, AppearanceMode, LAYOUT_SCHEMA_VERSION};
use krad_protocol::{Command, EnvironmentCommand, Reply, Scope};
use krad_store::LayoutFile;
use std::path::PathBuf;
use std::time::Instant;

struct TestProfile(PathBuf);

impl TestProfile {
    fn create() -> io::Result<Self> {
        let path = std::env::temp_dir().join(format!("krad-rune-{}", new_uuid()));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }

    fn wait_for_shutdown(&self) -> io::Result<()> {
        self.once_free(lock_runtime).map(drop)
    }

    fn once_free<T>(&self, take: impl Fn(&Path) -> io::Result<Option<T>>) -> io::Result<T> {
        let deadline = Instant::now() + SETTLE_TIMEOUT;
        loop {
            if let Some(taken) = take(&self.0)? {
                return Ok(taken);
            }
            if Instant::now() >= deadline {
                return Err(io::Error::other("runtime.lock was not released"));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for TestProfile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn enable_bridge_wake(s: &mut crate::State, wake: rune::Waker) {
    s.home.bridge.enable(wake);
}

fn quit_app(state: crate::State) -> rune::Runtime<crate::State> {
    let mut spec = rune::AppSpec::without_init("Krad test", crate::WINDOW, crate::app::view);
    spec.setup = Some(enable_bridge_wake);
    rune::App::new(spec)
        .with_state(state)
        .on_quit_cleanup(crate::app::QUIT_CLEANUP_TIMEOUT, crate::app::quit_cleanup)
        .headless_runtime(
            crate::WINDOW,
            rune::Env {
                system_dark: true,
                scale: 1.,
            },
        )
}

#[test]
fn giving_up_the_bridge_link_lets_the_runtime_stop() -> Result<(), Box<dyn std::error::Error>> {
    let dir = TestProfile::create()?;
    let connection = connect_in(&dir.0)?.ok_or("busy")?;
    let mut bridge = crate::runtime::bridge::Bridge::for_connection(connection)?;
    let worker = bridge.give_up().ok_or("missing bridge worker")?;
    worker.join().map_err(|_| "bridge worker panicked")?;
    let reopened = dir.once_free(connect_in)?;
    drop(reopened);
    Ok(dir.wait_for_shutdown()?)
}

#[test]
fn quit_cleanup_without_a_bridge_link_finishes_at_once() {
    let mut rt = quit_app(crate::State::default());
    rt.frame(0.0);
    assert_eq!(rt.quit_cleanup_status(), rune::QuitCleanupStatus::Idle);
    assert_eq!(
        rt.request_quit(rune::QuitReason::User),
        rune::QuitResponse::Quit
    );
    assert_eq!(rt.quit_cleanup_status(), rune::QuitCleanupStatus::Completed);
    assert!(rt.window_closed());
}

#[test]
fn quit_cleanup_waits_for_the_runtime_to_stop() -> Result<(), Box<dyn std::error::Error>> {
    let dir = TestProfile::create()?;
    let connection = connect_in(&dir.0)?.ok_or("busy")?;
    let mut state = crate::State::default();
    state.home.bridge = crate::runtime::bridge::Bridge::for_connection(connection)?;
    let mut rt = quit_app(state);
    rt.frame(0.0);
    assert_eq!(
        rt.request_quit(rune::QuitReason::User),
        rune::QuitResponse::Quit
    );
    assert_eq!(rt.quit_cleanup_status(), rune::QuitCleanupStatus::Waiting);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let home = &mut rt.state.home;
        assert!(!home.bridge.poll(&mut home.chat, None, true));
        assert!(!home.bridge.linked());
        if rt.quit_cleanup_status() != rune::QuitCleanupStatus::Waiting {
            break;
        }
        if Instant::now() >= deadline {
            return Err("quit cleanup did not finish".into());
        }
        std::thread::sleep(Duration::from_millis(5));
        rt.frame(0.0);
    }
    assert_eq!(rt.quit_cleanup_status(), rune::QuitCleanupStatus::Completed);
    assert!(rt.window_closed());
    let reopened = dir.once_free(connect_in)?;
    drop(reopened);
    Ok(dir.wait_for_shutdown()?)
}

#[test]
fn lock_survives_the_window_until_the_last_client_shuts_down() -> io::Result<()> {
    let dir = TestProfile::create()?;
    let path = dir.0.join(LOCK_FILE);
    fs::write(&path, "owner")?;
    let desktop = OpenOptions::new().write(true).open(&path)?;
    desktop.try_lock().map_err(io::Error::other)?;
    assert!(connect_in(&dir.0)?.is_none());
    assert_eq!(fs::read_to_string(&path)?, "owner");
    drop(desktop);
    let connection = dir.once_free(connect_in)?;
    let client = connection.client.clone();
    assert!(connect_in(&dir.0)?.is_none());
    drop(connection);
    assert!(connect_in(&dir.0)?.is_none());
    drop(client);
    dir.wait_for_shutdown()
}

#[test]
fn no_migration_or_replacement_on_invalid_state() -> io::Result<()> {
    let dir = TestProfile::create()?;
    let path = LayoutFile::State.path_in(&dir.0);
    fs::write(&path, b"broken")?;
    assert!(connect_in(&dir.0).is_err());
    assert_eq!(fs::read(&path)?, b"broken");
    dir.wait_for_shutdown()
}

#[test]
fn startup_is_passive_and_explicit_edits_preserve_unreadable_environments(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = TestProfile::create()?;
    let state = serde_json::to_vec(&serde_json::json!({
        "version": LAYOUT_SCHEMA_VERSION,
        "environments": [
            {"name":"workspace", "next_id":2,
             "nodes":[{"id":1,"title":"Terminal","state":"Working"}],
             "meta":{"1":{"cwd":"/project","scrollback":["saved output"]}}},
            {"unrecognized_environment":true}
        ]
    }))?;
    let view = br#"{"active":"workspace","unknown_view_field":123}"#;
    let settings = br#"{"appearance":"Dark","unknown_settings_field":true}"#;
    let files = [
        (LayoutFile::State.path_in(&dir.0), state.as_slice()),
        (LayoutFile::View.path_in(&dir.0), view.as_slice()),
        (settings_file_in(&dir.0), settings.as_slice()),
    ];
    for (path, bytes) in &files {
        fs::write(path, bytes)?;
    }
    let connection = connect_in(&dir.0)?.ok_or("busy")?;
    let handle = connection.client.handle();
    let snapshot = handle
        .snapshot(Scope::Runtime)
        .wait_timeout(SETTLE_TIMEOUT)?;
    assert_eq!(snapshot.environments.len(), 1);
    assert_eq!(snapshot.settings.appearance, AppearanceMode::Dark);
    assert_eq!(snapshot.terminals.len(), 0);
    assert_eq!(snapshot.chats.len(), 0);
    handle.settle().wait_timeout(SETTLE_TIMEOUT)?;
    for (path, bytes) in &files {
        assert_eq!(fs::read(path)?, *bytes);
    }
    let close = Command::Environments(EnvironmentCommand::Close {
        environment: snapshot.environments[0].name.clone(),
    });
    assert_eq!(
        handle
            .send(handle.next_request(), close)
            .wait_timeout(SETTLE_TIMEOUT)?,
        Reply::Accepted
    );
    drop(connection);
    dir.wait_for_shutdown()?;
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&files[0].0)?)?;
    assert_eq!(
        saved["environments"],
        serde_json::json!([{"unrecognized_environment":true}])
    );
    for (path, bytes) in files.into_iter().skip(1) {
        assert_eq!(fs::read(path)?, bytes);
    }
    Ok(())
}
#[test]
fn settings_reach_the_profile_file_only_when_applied() -> Result<(), Box<dyn std::error::Error>> {
    use crate::features::settings::{adapter, Action};
    let dir = TestProfile::create()?;
    let path = settings_file_in(&dir.0);
    let original = br#"{"appearance":"Light","unknown_settings_field":true}"#;
    fs::write(&path, original)?;
    let connection = connect_in(&dir.0)?.ok_or("busy")?;
    let client = &connection.client;
    let mut watch = adapter::watch(client);
    let handle = client.handle();
    handle.settle().wait_timeout(SETTLE_TIMEOUT)?;
    let loaded = watch.poll()?;
    let Some(adapter::Update::Loaded(loaded)) = loaded.first() else {
        return Err("missing settings snapshot".into());
    };
    assert_eq!(loaded.settings.appearance, AppearanceMode::Light);
    assert_eq!(fs::read(&path)?, original);
    let unchanged = Action::Save(Box::new(loaded.settings.clone()));
    assert_eq!(
        adapter::run(client, unchanged),
        Some(adapter::Update::Saved(Box::new(loaded.settings.clone())))
    );
    assert_eq!(fs::read(&path)?, original);
    let edited = Settings {
        appearance: AppearanceMode::Dark,
        window_material: krad_domain::WindowMaterial::Opaque,
        themes: Some(krad_domain::ThemeSelection {
            dark: krad_domain::ThemeId("krad-dusk".into()),
            ..krad_domain::ThemeSelection::default()
        }),
        ..loaded.settings.clone()
    };
    assert_eq!(
        adapter::run(client, Action::Save(Box::new(edited.clone()))),
        Some(adapter::Update::Saved(Box::new(edited.clone())))
    );
    assert_eq!(
        serde_json::from_slice::<Settings>(&fs::read(&path)?)?,
        edited
    );
    drop(connection);
    dir.wait_for_shutdown()?;
    assert_eq!(
        serde_json::from_slice::<Settings>(&fs::read(&path)?)?,
        edited
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn an_apply_that_cannot_write_reports_the_failure() -> Result<(), Box<dyn std::error::Error>> {
    use crate::features::settings::{adapter, Action};
    use std::os::unix::fs::PermissionsExt;
    const READ_ONLY_DIR: u32 = 0o555;
    const WRITABLE_DIR: u32 = 0o755;
    let dir = TestProfile::create()?;
    let connection = connect_in(&dir.0)?.ok_or("busy")?;
    fs::set_permissions(&dir.0, fs::Permissions::from_mode(READ_ONLY_DIR))?;
    let edited = Settings {
        appearance: AppearanceMode::Dark,
        ..Settings::default()
    };
    let outcome = adapter::run(&connection.client, Action::Save(Box::new(edited.clone())));
    fs::set_permissions(&dir.0, fs::Permissions::from_mode(WRITABLE_DIR))?;
    let Some(adapter::Update::NotSaved(error)) = outcome else {
        return Err(format!("expected a write failure, got {outcome:?}").into());
    };
    assert!(error.starts_with("Could not write settings.json"));
    assert!(!settings_file_in(&dir.0).exists());
    let client = &connection.client;
    client.handle().settle().wait_timeout(SETTLE_TIMEOUT)?;
    assert!(!settings_file_in(&dir.0).exists());
    let retry = adapter::run(client, Action::Save(Box::new(edited.clone())));
    assert_eq!(
        retry,
        Some(adapter::Update::Saved(Box::new(edited.clone())))
    );
    assert_eq!(
        serde_json::from_slice::<Settings>(&fs::read(settings_file_in(&dir.0))?)?,
        edited
    );
    drop(connection);
    dir.wait_for_shutdown()?;
    let reopened = connect_in(&dir.0)?.ok_or("busy")?;
    assert_eq!(
        reopened
            .client
            .handle()
            .settings()
            .wait_timeout(SETTLE_TIMEOUT)?,
        edited
    );
    drop(reopened);
    dir.wait_for_shutdown()?;
    Ok(())
}

fn check_distant_page(
    client: &krad_client::InProcess,
    watch: &mut crate::runtime::chat::feed::Watch,
    history: &krad_protocol::AgentRef,
    messages: &[krad_domain::ChatMessage],
) -> Result<(), Box<dyn std::error::Error>> {
    let until = 102;
    watch.seek(client, until);
    client.handle().settle().wait_timeout(SETTLE_TIMEOUT)?;
    let (end, result) = watch.sought().ok_or("Missing requested history page")?;
    let page = result?;
    assert_eq!(end, until);
    assert_eq!(&page.chat, history);
    assert_eq!(page.from, until - crate::features::chat::PAGE_SIZE);
    assert_eq!(page.messages, messages[page.from..until]);
    assert!(watch.sought().is_none());
    assert!(watch.poll(client)?.is_none());
    Ok(())
}

#[test]
fn offline_chats_open_and_page_existing_history_without_sending_a_prompt(
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::{runtime::chat::commands as chat_commands, runtime::chat::feed as chat_feed};
    use krad_domain::{
        new_session_id, AcpWanted, AgentPreset, ChatMessage, LiveSession, Speaker, TerminalId,
    };
    use krad_protocol::{AgentRef, ChatCommand, ChatOpen};

    let dir = TestProfile::create()?;
    let state = serde_json::to_vec(&serde_json::json!({
        "version": LAYOUT_SCHEMA_VERSION,
        "environments": [{
            "name":"offline", "next_id":3, "meta":{},
            "nodes":[
                {"id":1,"title":"Empty","state":"Idle","kind":"Chat","harness":"Gateway"},
                {"id":2,"title":"History","state":"Idle","kind":"Chat","harness":"Gateway"}
            ]
        }]
    }))?;
    fs::write(LayoutFile::State.path_in(&dir.0), &state)?;
    let connection = connect_in(&dir.0)?.ok_or("busy")?;
    let client = &connection.client;
    let handle = client.handle();
    let snapshot = handle
        .snapshot(Scope::Runtime)
        .wait_timeout(SETTLE_TIMEOUT)?;
    let env = snapshot
        .environments
        .first()
        .ok_or("Missing test environment")?;
    let key = |id| AgentRef {
        environment: env.name.clone(),
        terminal: TerminalId(id),
    };
    let empty = key(1);
    chat_commands::open(client, env, empty.terminal)?;
    let mut first = chat_feed::watch(client, empty);
    handle.settle().wait_timeout(SETTLE_TIMEOUT)?;
    let summary = first.poll(client)?.ok_or("Missing newly opened chat")?;
    assert_eq!(summary.tail.len, 0);
    assert!(!summary.state.alive);

    let history = key(2);
    let messages: Vec<_> = (0..350)
        .map(|i| ChatMessage::new(Speaker::Assistant, format!("Saved entry {i}")))
        .collect();
    let start = ChatOpen {
        harness: AgentPreset::Gateway,
        model: None,
        effort: None,
        permission_mode: None,
        mcp_servers: None,
        acp: AcpWanted::default(),
        session: LiveSession::Start(new_session_id()),
        messages: messages.clone(),
        notices: Vec::new(),
    };
    chat_commands::submit(
        client,
        ChatCommand::Open {
            chat: history.clone(),
            start: Box::new(start),
        },
    )?;
    chat_commands::open(client, env, history.terminal)?;
    let mut watch = chat_feed::watch(client, history.clone());
    handle.settle().wait_timeout(SETTLE_TIMEOUT)?;
    let mut summary = watch.poll(client)?.ok_or("Missing history snapshot")?;
    assert_eq!(
        summary.tail.messages.len(),
        crate::features::chat::PAGE_SIZE
    );
    assert_eq!(
        summary.tail.from,
        messages.len() - crate::features::chat::PAGE_SIZE
    );
    check_distant_page(client, &mut watch, &history, &messages)?;
    while summary.tail.from > 0 {
        let previous = summary.tail.from;
        handle.settle().wait_timeout(SETTLE_TIMEOUT)?;
        assert!(watch.poll(client)?.is_none());
        watch.more();
        assert!(watch.poll(client)?.is_none());
        handle.settle().wait_timeout(SETTLE_TIMEOUT)?;
        summary = watch.poll(client)?.ok_or("Missing earlier messages")?;
        assert_eq!(
            summary.tail.from,
            previous.saturating_sub(crate::features::chat::PAGE_SIZE)
        );
    }
    assert_eq!(summary.tail.chat, history);
    assert_eq!(summary.tail.messages.len(), messages.len());
    for (index, message) in messages.iter().enumerate() {
        assert_eq!(&summary.tail.messages[index], message);
    }
    assert!(!summary.state.alive);
    assert!(!summary.state.working);
    drop(connection);
    dir.wait_for_shutdown()?;
    assert_eq!(fs::read(LayoutFile::State.path_in(&dir.0))?, state);
    Ok(())
}

#[test]
fn opening_kraddies_keeps_legacy_files_and_unreadable_digests_intact(
) -> Result<(), Box<dyn std::error::Error>> {
    use krad_domain::{
        AgentPreset, Automation, AutomationId, Kraddie, KraddieFile, KRADDIE_FILE_EXTENSION,
    };
    let dir = TestProfile::create()?;
    let root = dir.0.join("kraddies");
    let person = Kraddie::new("Night Owl".parse()?, AgentPreset::ClaudeCode);
    let id = person.id();
    let data = root.join(id.as_str());
    fs::create_dir_all(&data)?;
    let file = root.join(format!("{id}.{KRADDIE_FILE_EXTENSION}"));
    let routine = Automation::new(AutomationId(1), "Sweep".parse()?);
    let original = KraddieFile::new(person, vec![routine]).write()?;
    fs::write(&file, &original)?;
    let digests = data.join("digests.json");
    fs::write(&digests, b"broken")?;
    let first = connect_in(&dir.0)?.ok_or("busy")?;
    assert_eq!(
        first
            .client
            .handle()
            .snapshot(Scope::Runtime)
            .wait_timeout(SETTLE_TIMEOUT)?
            .kraddies
            .kraddies
            .len(),
        0
    );
    drop(first);
    dir.wait_for_shutdown()?;
    let connection = connect_with_shelf(&dir.0, true)?.ok_or("busy")?;
    let handle = connection.client.handle();
    let snapshot = handle
        .snapshot(Scope::Runtime)
        .wait_timeout(SETTLE_TIMEOUT)?;
    assert_eq!(snapshot.kraddies.kraddies.len(), 1);
    assert_eq!(snapshot.kraddies.kraddies[0].automations.len(), 1);
    assert!(snapshot.kraddies.kraddies[0].automations[0]
        .history
        .is_empty());
    drop(connection);
    dir.wait_for_shutdown()?;
    assert_eq!(fs::read_to_string(file)?, original);
    assert_eq!(fs::read(digests)?, b"broken");
    assert_eq!(fs::read_dir(root)?.count(), 2);
    Ok(())
}

#[test]
fn only_a_manual_save_adds_a_kraddie_to_the_profile() -> Result<(), Box<dyn std::error::Error>> {
    use krad_domain::{AgentPreset, Kraddie};
    use krad_protocol::KraddieCommand;
    let dir = TestProfile::create()?;
    let root = dir.0.join("kraddies");
    let connection = connect_with_shelf(&dir.0, true)?.ok_or("busy")?;
    let handle = connection.client.handle();
    let initial = handle
        .snapshot(Scope::Runtime)
        .wait_timeout(SETTLE_TIMEOUT)?;
    assert_eq!(initial.kraddies.kraddies.len(), 0);
    assert!(!root.exists());
    let person = Kraddie::new("Manual".parse()?, AgentPreset::ClaudeCode);
    let id = person.id();
    let save = Command::Kraddie(KraddieCommand::Save {
        kraddie: Box::new(person),
        replaced: None,
    });
    assert_eq!(
        handle
            .send(handle.next_request(), save)
            .wait_timeout(SETTLE_TIMEOUT)?,
        Reply::Accepted
    );
    drop(connection);
    dir.wait_for_shutdown()?;
    let saved = krad_store::KraddieShelf::at(root).read_all_without_migration();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].kraddie.id(), id);
    Ok(())
}

#[test]
fn a_served_phone_connection_lets_the_runtime_stop() -> Result<(), Box<dyn std::error::Error>> {
    use crate::runtime::connect::{Host, Order, Place, Reach, Update};
    use krad_web_listener::{write_web_access, WebAccess};

    let dir = TestProfile::create()?;
    let connection = connect_in(&dir.0)?.ok_or("busy")?;
    let served = dir.0.join("runtime");
    fs::create_dir_all(&served)?;
    let access = WebAccess {
        bind: "127.0.0.1:0".parse()?,
        tls: None,
        names: Vec::new(),
    };
    write_web_access(&served, &access)?;
    let host = Host::start(&connection.client, &dir.0);
    host.order(&Order::Invite)
        .map_err(|_| "the host stopped early")?;
    let deadline = Instant::now() + SETTLE_TIMEOUT;
    let mut heard = Vec::new();
    while heard.len() < 2 {
        assert!(Instant::now() < deadline, "heard only {heard:?}");
        heard.extend(host.updates());
        std::thread::sleep(Duration::from_millis(5));
    }
    let [Update::Status(status), Update::Invited(invite)] = heard.as_slice() else {
        return Err("a status and a code were expected".into());
    };
    assert_eq!(
        status.reach,
        Reach::Serving(Place::ThisComputer, invite.address.clone())
    );
    drop(host);
    let address = invite.address.trim_start_matches("http://");
    let deadline = Instant::now() + SETTLE_TIMEOUT;
    while std::net::TcpStream::connect(address).is_ok() {
        assert!(Instant::now() < deadline, "the address stayed open");
    }
    drop(connection);
    Ok(dir.wait_for_shutdown()?)
}

#[test]
fn a_browser_on_this_computer_is_served_on_loopback_only() -> Result<(), Box<dyn std::error::Error>>
{
    use crate::runtime::connect::{Host, Operation, Order, Place, Reach, Update};
    use krad_web_listener::{read_web_access, write_web_access, TlsFiles, WebAccess};

    fn next_update(host: &Host) -> Result<Update, Box<dyn std::error::Error>> {
        let deadline = Instant::now() + SETTLE_TIMEOUT;
        while Instant::now() < deadline {
            if let Some(update) = host.updates().next() {
                return Ok(update);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Err("no update was heard".into())
    }

    fn next_reach(host: &Host) -> Result<Reach, Box<dyn std::error::Error>> {
        match next_update(host)? {
            Update::Status(status) => Ok(status.reach),
            other => Err(format!("heard {other:?}").into()),
        }
    }

    let dir = TestProfile::create()?;
    let connection = connect_in(&dir.0)?.ok_or("busy")?;
    let served = dir.0.join("runtime");
    fs::create_dir_all(&served)?;
    let tailnet = WebAccess {
        bind: "100.101.102.103:7421".parse()?,
        tls: Some(TlsFiles {
            certificate: served.join("missing.crt"),
            key: served.join("missing.key"),
        }),
        names: vec!["laptop.tailnet.ts.net".to_owned()],
    };
    write_web_access(&served, &tailnet)?;
    let host = Host::start(&connection.client, &dir.0);
    let send = |order| host.order(&order).map_err(|_| "the host stopped early");
    send(Order::Report)?;
    assert!(matches!(
        next_reach(&host)?,
        Reach::Waiting(Place::Tailnet, _)
    ));
    send(Order::TurnOnLocal)?;
    match next_reach(&host)? {
        Reach::Serving(Place::ThisComputer, address) => {
            assert_eq!(address, "http://127.0.0.1:7421");
        }
        Reach::Waiting(Place::ThisComputer, problem) => {
            assert!(problem.starts_with("could not listen on 127.0.0.1:7421"));
            assert_eq!(
                next_update(&host)?,
                Update::Failed(Operation::Serving, problem)
            );
        }
        other => return Err(format!("unexpected {other:?}").into()),
    }
    let saved = read_web_access(&served)?.ok_or("nothing was saved")?;
    assert!(saved.bind.ip().is_loopback() && saved.tls.is_none() && saved.names.is_empty());
    send(Order::TurnOff)?;
    assert_eq!(next_reach(&host)?, Reach::Off);
    assert_eq!(read_web_access(&served)?, None);
    drop(host);
    drop(connection);
    Ok(dir.wait_for_shutdown()?)
}
