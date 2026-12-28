use super::*;
use krad_runtime::{Runtime, RuntimeSetup};
use krad_web_listener::{read_web_access, write_web_access};
use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::path::PathBuf;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const PROMPT: Duration = Duration::from_secs(10);
const NEVER: Duration = Duration::from_mins(5);

struct Profile(PathBuf);

impl Profile {
    fn create(name: &str) -> io::Result<Self> {
        let dir = std::env::temp_dir().join(format!("rune-connect-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("runtime"))?;
        Ok(Self(dir))
    }

    fn saved(&self) -> PathBuf {
        self.0.join("runtime")
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

struct Asked {
    host: Host,
    asking: Receiver<Cancellation>,
}

fn silent_tailscale(profile: &Profile) -> Result<Asked, Box<dyn std::error::Error>> {
    let client = InProcess::new(Runtime::start(RuntimeSetup::default())?);
    let (asked, asking) = channel();
    let host = Host::start_with(&client, &profile.0, |_| {
        move |cancel: &Cancellation| {
            asked.send(cancel.clone()).map_err(io::Error::other)?;
            if cancel.wait(NEVER) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            Err(io::ErrorKind::TimedOut.into())
        }
    });
    Ok(Asked { host, asking })
}

fn loopback() -> Result<WebAccess, std::net::AddrParseError> {
    Ok(WebAccess {
        bind: "127.0.0.1:0".parse()?,
        tls: None,
        names: Vec::new(),
    })
}

fn send(host: &Host, order: &Order) -> TestResult {
    host.order(order)
        .map_err(|_| "Krad Connect stopped early".into())
}

fn heard(host: &Host) -> Result<Update, Box<dyn std::error::Error>> {
    Ok(host.updates.recv_timeout(PROMPT)?)
}

fn reach(host: &Host) -> Result<Reach, Box<dyn std::error::Error>> {
    match heard(host)? {
        Update::Status(status) => Ok(status.reach),
        other => Err(format!("heard {other:?}").into()),
    }
}

#[test]
fn closing_does_not_wait_for_a_silent_tailscale() -> TestResult {
    let profile = Profile::create("close")?;
    let Asked { host, asking } = silent_tailscale(&profile)?;
    send(&host, &Order::TurnOnTailnet(Cancellation::default()))?;
    let cancel = asking.recv_timeout(PROMPT)?;
    let start = Instant::now();
    drop(host);
    assert!(start.elapsed() < PROMPT);
    assert!(cancel.is_cancelled());
    Ok(())
}

#[test]
fn turning_it_off_cancels_tailscale_and_reports_it_off() -> TestResult {
    let profile = Profile::create("off")?;
    let Asked { host, asking } = silent_tailscale(&profile)?;
    send(&host, &Order::TurnOnTailnet(Cancellation::default()))?;
    let cancel = asking.recv_timeout(PROMPT)?;
    assert_eq!(reach(&host)?, Reach::Off);
    send(&host, &Order::TurnOff)?;
    assert_eq!(reach(&host)?, Reach::Off);
    assert!(cancel.is_cancelled());
    send(&host, &Order::Report)?;
    assert_eq!(reach(&host)?, Reach::Off);
    assert_eq!(read_web_access(&profile.saved())?, None);
    Ok(())
}

#[test]
fn cancelling_tailscale_keeps_the_local_server_its_browsers_and_its_settings() -> TestResult {
    let profile = Profile::create("keep")?;
    write_web_access(&profile.saved(), &loopback()?)?;
    let saved = read_web_access(&profile.saved())?;
    let Asked { host, asking } = silent_tailscale(&profile)?;
    send(&host, &Order::Report)?;
    let served = reach(&host)?;
    let Reach::Serving(Place::ThisComputer, address) = &served else {
        return Err(format!("not served: {served:?}").into());
    };
    let mut browser = TcpStream::connect(address.trim_start_matches("http://"))?;
    browser.set_read_timeout(Some(PROMPT))?;
    browser.write_all(b"GET / HTTP/1.1\r\n")?;
    let request = Cancellation::default();
    send(&host, &Order::TurnOnTailnet(request.clone()))?;
    let cancel = asking.recv_timeout(PROMPT)?;
    assert_eq!(cancel, request);
    send(&host, &Order::CancelTailnet(request))?;
    assert_eq!(reach(&host)?, served);
    assert!(cancel.is_cancelled());
    assert_eq!(read_web_access(&profile.saved())?, saved);
    let host_name = address.trim_start_matches("http://");
    write!(browser, "Host: {host_name}\r\nConnection: close\r\n\r\n")?;
    let mut answer = [0; 8];
    browser.read_exact(&mut answer)?;
    assert_eq!(&answer, b"HTTP/1.1");
    Ok(())
}

#[test]
fn phones_are_invited_and_removed_while_tailscale_is_silent() -> TestResult {
    let profile = Profile::create("answers")?;
    write_web_access(&profile.saved(), &loopback()?)?;
    let Asked { host, asking } = silent_tailscale(&profile)?;
    send(&host, &Order::TurnOnTailnet(Cancellation::default()))?;
    let cancel = asking.recv_timeout(PROMPT)?;
    assert!(matches!(
        reach(&host)?,
        Reach::Serving(Place::ThisComputer, _)
    ));
    send(&host, &Order::Invite)?;
    assert!(matches!(heard(&host)?, Update::Invited(_)));
    send(&host, &Order::Forget("0123456789abcdef".parse()?))?;
    send(&host, &Order::Report)?;
    assert!(matches!(
        reach(&host)?,
        Reach::Serving(Place::ThisComputer, _)
    ));
    assert!(!cancel.is_cancelled());
    Ok(())
}

#[test]
fn what_tailscale_answers_is_served_or_explained() -> TestResult {
    let profile = Profile::create("answered")?;
    let client = InProcess::new(Runtime::start(RuntimeSetup::default())?);
    let access = loopback()?;
    let host = Host::start_with(&client, &profile.0, |_| {
        move |_: &Cancellation| Ok(access.clone())
    });
    let request = Cancellation::default();
    send(&host, &Order::TurnOnTailnet(request.clone()))?;
    assert_eq!(reach(&host)?, Reach::Off);
    assert_eq!(heard(&host)?, Update::Ready(request.clone()));
    assert_eq!(read_web_access(&profile.saved())?, None);
    send(&host, &Order::ServeTailnet(request))?;
    assert!(matches!(reach(&host)?, Reach::Serving(..)));
    assert!(read_web_access(&profile.saved())?.is_some());
    drop(host);

    let refusing = Profile::create("refused")?;
    let host = Host::start_with(&client, &refusing.0, |_| {
        |_: &Cancellation| Err(io::Error::other("Tailscale is turned off"))
    });
    send(&host, &Order::TurnOnTailnet(Cancellation::default()))?;
    assert_eq!(reach(&host)?, Reach::Off);
    assert_eq!(
        heard(&host)?,
        Update::Failed(Operation::Serving, "Tailscale is turned off".into())
    );
    Ok(())
}

mod cancelling;
