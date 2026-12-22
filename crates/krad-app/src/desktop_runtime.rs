use krad_agents::CliPlace;
use krad_protocol::Problem;
use krad_runtime::{
    layout_opening_state, BusSetup, Clock, EnvironmentsSetup, EventsSetup, HostTools,
    KraddiesSetup, Runtime, RuntimeClock, RuntimeHandle, RuntimeSetup, SettingsSetup,
};
use krad_store::{
    config_dir, open_layout, read_settings, read_user_themes, ChatImages, LayoutFile, Secrets,
};
use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

const LOCK_FILE: &str = "runtime.lock";
const HELD: &str = "another Krad ADE already runs with this config folder; close it first";
const NO_CONFIG: &str = "there is no config folder";

pub(crate) struct RuntimeLock {
    _held: File,
}

pub(crate) fn config_folder() -> io::Result<PathBuf> {
    config_dir().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, NO_CONFIG))
}

/// # Errors
///
/// Fails when the lock cannot be made or another runtime of this computer holds it.
pub(crate) fn lock_runtime(config: &Path) -> io::Result<RuntimeLock> {
    std::fs::create_dir_all(config)?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(config.join(LOCK_FILE))?;
    match file.try_lock() {
        Ok(()) => Ok(RuntimeLock { _held: file }),
        Err(TryLockError::WouldBlock) => Err(io::Error::new(io::ErrorKind::WouldBlock, HELD)),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

fn opened_layout() -> (krad_domain::Layout, EnvironmentsSetup, Vec<Problem>) {
    let state_file = config_dir().map(|dir| LayoutFile::State.path_in(&dir));
    layout_opening_state(open_layout(), state_file)
}

pub(crate) struct Started {
    pub(crate) layout: krad_domain::Layout,
    pub(crate) settings: krad_domain::Settings,
    pub(crate) user_themes: Vec<krad_domain::Theme>,
    pub(crate) host_tools: HostTools,
    pub(crate) runtime: RuntimeHandle,
}

/// # Errors
///
/// Fails when the runtime cannot start.
pub(crate) fn start_desktop_runtime(clock: Clock) -> io::Result<Started> {
    for (name, value) in krad_ui::login_shell_env() {
        std::env::set_var(name, value);
    }
    let (layout, environments, startup_problems) = opened_layout();
    let settings = read_settings();
    let user_themes = read_user_themes();
    let host_tools = HostTools::discover();
    let bus = CliPlace::find().map(|cli| BusSetup {
        cli_dir: cli.dir(),
        config_dir: config_dir(),
    });
    let runtime = Runtime::start(RuntimeSetup {
        bus,
        events: Some(EventsSetup::in_config_folder()),
        environments,
        settings: SettingsSetup::in_config_folder(settings.clone()),
        kraddies: KraddiesSetup::in_config_folder(clock),
        secrets: Secrets::system(),
        chat_images: ChatImages::in_config_folder(),
        host_tools: host_tools.clone(),
        own_runner: None,
        startup_problems,
        clock: RuntimeClock::default(),
        terminals_on_demand: false,
        save_after_client_edits: false,
    })?;
    Ok(Started {
        layout,
        settings,
        user_themes,
        host_tools,
        runtime,
    })
}
