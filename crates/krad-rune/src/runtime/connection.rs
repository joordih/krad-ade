use krad_client::InProcess;
use krad_domain::{LocalMoment, Settings};
use krad_runtime::{
    Clock, Delegated, EnvironmentsSetup, KraddiesSetup, Runtime, RuntimeSetup, SettingsSetup,
};
use krad_store::settings_file_in;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, ErrorKind};
use std::path::Path;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

mod delegations;

const LOCK_FILE: &str = "runtime.lock";
pub(crate) const SETTLE_TIMEOUT: Duration = Duration::from_secs(3);

pub(crate) struct Connection {
    pub(crate) client: InProcess,
    pub(crate) dir: std::path::PathBuf,
    pub(crate) tool_asks: Receiver<Delegated>,
    _lock: Arc<File>,
}

impl Drop for Connection {
    fn drop(&mut self) {
        let _ = self.client.handle().settle().wait_timeout(SETTLE_TIMEOUT);
    }
}

fn lock_runtime(dir: &Path) -> io::Result<Option<File>> {
    fs::create_dir_all(dir)?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(LOCK_FILE))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

pub(crate) fn read_settings(dir: &Path) -> io::Result<Settings> {
    let bytes = match fs::read(settings_file_in(dir)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Settings::default()),
        Err(error) => return Err(error),
    };
    serde_json::from_slice(&bytes)
        .map_err(|error| io::Error::new(ErrorKind::InvalidData, format!("settings.json: {error}")))
}

fn runtime_clock_holding_lock(lock: Arc<File>) -> Clock {
    Clock::new(move || {
        let _held_until_runtime_drops = &lock;
        LocalMoment::utc(SystemTime::now())
    })
}

pub(crate) fn connect_in(dir: &Path) -> io::Result<Option<Connection>> {
    connect_with_shelf(dir, crate::COMPANIONS_ENABLED)
}

pub(crate) fn connect_with_shelf(dir: &Path, companions: bool) -> io::Result<Option<Connection>> {
    let Some(file) = lock_runtime(dir)? else {
        return Ok(None);
    };
    let lock = Arc::new(file);
    let (layout, file) = crate::runtime::profile::read_layout(dir).map_err(io::Error::other)?;
    let settings = read_settings(dir)?;
    let handle = Runtime::start(RuntimeSetup {
        environments: EnvironmentsSetup {
            state: layout.state,
            file,
        },
        terminals_on_demand: true,
        save_after_client_edits: true,
        chat_images: Some(krad_store::ChatImages::attachments_only(dir.to_owned())),
        artifacts: Some(krad_store::Artifacts::new(dir.to_owned())),
        settings: SettingsSetup {
            settings,
            file: Some(settings_file_in(dir)),
        },
        kraddies: KraddiesSetup {
            manual_only: true,
            shelf: companions.then(|| krad_store::KraddieShelf::at(dir.join("kraddies"))),
            clock: runtime_clock_holding_lock(Arc::clone(&lock)),
            ..KraddiesSetup::default()
        },
        #[cfg(not(test))]
        bus: krad_runtime::BusSetup::discover(dir.to_owned()),
        #[cfg(not(test))]
        secrets: krad_store::Secrets::system(),
        host_tools: krad_runtime::HostTools::existing_profile(dir),
        ..RuntimeSetup::default()
    })?;
    let tool_asks = delegations::answer(&handle)?;
    Ok(Some(Connection {
        client: InProcess::new(handle),
        dir: dir.to_owned(),
        tool_asks,
        _lock: lock,
    }))
}

pub(crate) fn connect() -> Result<Option<Connection>, String> {
    if std::env::args_os().any(|arg| arg == "--read-only") {
        return Err("Read only".into());
    }
    if cfg!(test) {
        return Ok(None);
    }
    let dir = krad_store::config_dir().ok_or("No Krad configuration directory")?;
    connect_in(&dir).map_err(|error| error.to_string())
}

pub(crate) fn offline_theme() -> Result<std::sync::Arc<crate::ui::theme::Source>, String> {
    if cfg!(test) {
        return Err("No offline profile in tests".into());
    }
    let dir = krad_store::config_dir().ok_or("Missing profile")?;
    let settings =
        crate::runtime::connection::read_settings(&dir).map_err(|error| error.to_string())?;
    Ok(std::sync::Arc::new(crate::ui::theme::Source::read(
        &settings,
    )))
}

#[cfg(test)]
#[path = "../../tests/flows/connection/suite.rs"]
mod tests;
