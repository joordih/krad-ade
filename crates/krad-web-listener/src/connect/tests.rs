use super::*;
use crate::config::{web_access_file, write_web_access, TlsFiles};
use krad_runtime::{Runtime, RuntimeSetup};
use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const FREED_LIMIT: Duration = Duration::from_secs(10);

struct Config(PathBuf);

impl Config {
    fn create(name: &str) -> io::Result<Self> {
        let dir = std::env::temp_dir().join(format!("krad-connect-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }

    fn connect(&self) -> Result<Connect, Box<dyn std::error::Error>> {
        Ok(Connect::new(
            Runtime::start(RuntimeSetup::default())?,
            &self.0,
        )?)
    }
}

impl Drop for Config {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn loopback(port: u16) -> WebAccess {
    WebAccess {
        bind: SocketAddr::from(([127, 0, 0, 1], port)),
        tls: None,
        names: Vec::new(),
    }
}

fn redeem(address: &str, code: &str) -> io::Result<String> {
    let host = address.trim_start_matches("http://");
    let body =
        format!(r#"{{"code":"{code}","install":"web-0123456789ab","device":"Test iPhone"}}"#);
    let mut socket = TcpStream::connect(host)?;
    write!(
        socket,
        "POST /pairing HTTP/1.1\r\nHost: {host}\r\nOrigin: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    let mut answer = String::new();
    socket.read_to_string(&mut answer)?;
    Ok(answer)
}

#[test]
fn a_phone_pairs_once_with_a_code_and_can_be_forgotten() -> TestResult {
    let config = Config::create("pair")?;
    let mut connect = config.connect()?;
    connect.resume();
    assert_eq!((connect.address(), connect.problem()), (None, None));
    assert!(connect.invite().is_err());
    write_web_access(connect.server.root(), &loopback(0))?;
    connect.resume();
    let address = connect.address().ok_or("not served")?.to_owned();
    assert_eq!(connect.machine(), None);
    let (code, _) = connect.invite()?;
    assert!(redeem(&address, code.expose())?.contains("krad-pairing="));
    assert!(!redeem(&address, code.expose())?.contains("krad-pairing="));
    let devices = connect.devices();
    let [phone] = devices.as_slice() else {
        return Err("one phone was expected".into());
    };
    assert_eq!(phone.device.to_string(), "Test iPhone");
    assert!(!phone.permissions.allows(PairingPermission::Admin));
    connect.forget(&phone.install)?;
    assert_eq!(connect.devices(), [] as [PairedDevice; 0]);
    connect.turn_off()?;
    assert_eq!(connect.address(), None);
    assert!(!connect.is_local());
    assert!(!web_access_file(connect.server.root()).exists());
    Ok(())
}

#[test]
fn a_busy_address_is_reported_and_served_once_it_is_free() -> TestResult {
    let config = Config::create("busy")?;
    let mut connect = config.connect()?;
    let taken = TcpListener::bind(("127.0.0.1", 0))?;
    assert!(connect.serve_local(taken.local_addr()?.port()).is_err());
    assert!(connect.is_local());
    drop(connect);
    let mut connect = config.connect()?;
    connect.resume();
    assert!(connect.is_local());
    assert_eq!(connect.address(), None);
    assert!(connect
        .problem()
        .is_some_and(|problem| problem.starts_with("could not listen on")));
    drop(taken);
    let deadline = Instant::now() + FREED_LIMIT;
    while connect.address().is_none() && Instant::now() < deadline {
        connect.resume();
    }
    assert!(connect.address().is_some());
    assert_eq!(connect.problem(), None);
    Ok(())
}

#[test]
fn settings_that_cannot_be_written_leave_the_earlier_ones_served() -> TestResult {
    let config = Config::create("unwritable")?;
    let mut connect = config.connect()?;
    connect.turn_on(&loopback(0))?;
    let address = connect.address().map(str::to_owned);
    let blocked = config
        .0
        .join(FOLDER)
        .join(format!(".web-access.json.tmp.{}", std::process::id()));
    std::fs::create_dir(&blocked)?;
    let mut other = loopback(0);
    other.names = vec!["other.test".to_owned()];
    assert!(connect.turn_on(&other).is_err());
    assert_eq!(connect.address().map(str::to_owned), address);
    assert_eq!(read_web_access(connect.server.root())?, Some(loopback(0)));
    std::fs::remove_dir(&blocked)?;
    connect.turn_on(&other)?;
    assert_eq!(read_web_access(connect.server.root())?, Some(other));
    Ok(())
}

#[test]
fn settings_that_could_not_be_removed_are_removed_later_and_never_served() -> TestResult {
    let config = Config::create("unremovable")?;
    let mut connect = config.connect()?;
    connect.turn_on(&loopback(0))?;
    let file = web_access_file(connect.server.root());
    let saved = std::fs::read(&file)?;
    std::fs::remove_file(&file)?;
    std::fs::create_dir(&file)?;
    assert!(connect.turn_off().is_err());
    assert_eq!(connect.address(), None);
    std::fs::remove_dir(&file)?;
    std::fs::write(&file, saved)?;
    connect.resume();
    assert_eq!((connect.address(), connect.problem()), (None, None));
    assert!(!file.exists());
    connect.turn_on(&loopback(0))?;
    drop(connect);
    let mut connect = config.connect()?;
    connect.resume();
    assert!(connect.address().is_some());
    Ok(())
}

#[test]
fn a_tailnet_address_uses_the_name_of_the_computer() {
    let access = WebAccess {
        tls: Some(TlsFiles {
            certificate: PathBuf::from("web.crt"),
            key: PathBuf::from("web.key"),
        }),
        names: vec!["laptop.tailnet.ts.net".to_owned()],
        ..loopback(7421)
    };
    assert_eq!(
        address_of(&access, access.bind),
        "https://laptop.tailnet.ts.net:7421"
    );
    assert_eq!(
        address_of(&loopback(7421), loopback(7421).bind),
        "http://127.0.0.1:7421"
    );
}
