use super::*;
use krad_runtime::{Runtime, RuntimeSetup};
use krad_web_listener::{read_web_access, write_web_access};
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
    send(&host, &Order::TurnOn(Place::Tailnet))?;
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
    send(&host, &Order::TurnOn(Place::Tailnet))?;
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
fn phones_are_invited_and_removed_while_tailscale_is_silent() -> TestResult {
    let profile = Profile::create("answers")?;
    write_web_access(&profile.saved(), &loopback()?)?;
    let Asked { host, asking } = silent_tailscale(&profile)?;
    send(&host, &Order::TurnOn(Place::Tailnet))?;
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
    send(&host, &Order::TurnOn(Place::Tailnet))?;
    let mut served = reach(&host)?;
    if served == Reach::Off {
        served = reach(&host)?;
    }
    assert!(matches!(served, Reach::Serving(..)));
    assert!(read_web_access(&profile.saved())?.is_some());
    drop(host);

    let refusing = Profile::create("refused")?;
    let host = Host::start_with(&client, &refusing.0, |_| {
        |_: &Cancellation| Err(io::Error::other("Tailscale is turned off"))
    });
    send(&host, &Order::TurnOn(Place::Tailnet))?;
    assert_eq!(reach(&host)?, Reach::Off);
    assert_eq!(
        heard(&host)?,
        Update::Failed("Tailscale is turned off".into())
    );
    Ok(())
}
