use super::command::tests::PROMPT;
use super::*;
use std::fs;
use std::sync::mpsc::channel;
use std::time::Instant;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[cfg(windows)]
const FAKE: (&str, &str) = (
    "tailscale.cmd",
    "@echo off\r\nif \"%1\"==\"status\" goto status\r\nif \"%1\"==\"version\" exit /b 0\r\necho asked> \"%~dp0asked\"\r\nping -n 20 127.0.0.1\r\nexit /b 0\r\n:status\r\necho {\"BackendState\":\"Running\",\"Self\":{\"DNSName\":\"pc.ts.net.\",\"TailscaleIPs\":[\"100.101.102.103\"]}}\r\n",
);
#[cfg(not(windows))]
const FAKE: (&str, &str) = (
    "tailscale",
    "#!/bin/sh\ncase \"$1\" in\nstatus) echo '{\"BackendState\":\"Running\",\"Self\":{\"DNSName\":\"pc.ts.net.\",\"TailscaleIPs\":[\"100.101.102.103\"]}}' ;;\nversion) ;;\n*) echo asked > \"$(dirname \"$0\")/asked\"; sleep 20 ;;\nesac\n",
);

struct FakeTailscale {
    dir: PathBuf,
    programs: Vec<PathBuf>,
}

impl FakeTailscale {
    fn install(name: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let dir =
            std::env::temp_dir().join(format!("krad-tailscale-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let program = dir.join(FAKE.0);
        write_program(&program)?;
        let deadline = Instant::now() + PROMPT;
        while tailscale(&program).arg("version").output().is_err() {
            if Instant::now() >= deadline {
                return Err("the fake tailscale does not run".into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(Self {
            dir,
            programs: vec![program],
        })
    }

    fn wait_until_asked(&self) -> TestResult {
        let deadline = Instant::now() + PROMPT;
        while !self.dir.join("asked").exists() {
            if Instant::now() >= deadline {
                return Err("no certificate was asked for".into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }
}

impl Drop for FakeTailscale {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.dir).ok();
    }
}

#[cfg(unix)]
fn write_program(program: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;

    fs::write(program, FAKE.1)?;
    fs::set_permissions(program, fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn write_program(program: &Path) -> io::Result<()> {
    fs::write(program, FAKE.1)
}

#[test]
fn a_certificate_that_never_comes_is_cancelled_and_writes_nothing() -> TestResult {
    let fake = FakeTailscale::install("cancel")?;
    let cancel = Cancellation::default();
    let (done, ended) = channel();
    let (programs, root, signal) = (fake.programs.clone(), fake.dir.clone(), cancel.clone());
    let asking = std::thread::spawn(move || {
        let access = web_access_from(&programs, &root, CERTIFICATE_LIMIT, &signal);
        done.send(access.err().map(|error| error.kind())).is_ok()
    });
    fake.wait_until_asked()?;
    cancel.cancel();
    assert_eq!(
        ended.recv_timeout(PROMPT)?,
        Some(io::ErrorKind::Interrupted)
    );
    assert!(asking.join().unwrap_or_default());
    assert!(!fake.dir.join(CERTIFICATE_FILE).exists());
    assert!(!fake.dir.join(KEY_FILE).exists());
    Ok(())
}

#[test]
fn a_certificate_that_never_comes_ends_at_its_limit() -> TestResult {
    let fake = FakeTailscale::install("limit")?;
    let start = Instant::now();
    let access = web_access_from(
        &fake.programs,
        &fake.dir,
        Duration::from_millis(300),
        &Cancellation::default(),
    );
    assert_eq!(
        access.err().map(|error| error.kind()),
        Some(io::ErrorKind::TimedOut)
    );
    assert!(start.elapsed() < PROMPT);
    Ok(())
}

#[test]
fn the_tailnet_name_and_ipv4_come_from_tailscale_status() {
    let status = br#"{"BackendState":"Running","Self":{"DNSName":"Laptop.Tailnet-ab12.ts.net.","TailscaleIPs":["fd7a:115c:a1e0::1","100.101.102.103"]}}"#;
    let (name, address) =
        tailnet_of(status).unwrap_or_else(|_| (String::new(), IpAddr::from([0, 0, 0, 0])));
    assert_eq!(name, "laptop.tailnet-ab12.ts.net");
    assert_eq!(address, IpAddr::from([100, 101, 102, 103]));
    assert_eq!(
        tailnet_of(br#"{"BackendState":"Running","Self":{"DNSName":"","TailscaleIPs":[]}}"#),
        Err(NO_TAILNET_NAME)
    );
    assert_eq!(
        tailnet_of(br#"{"BackendState":"Stopped","Self":{"DNSName":"","TailscaleIPs":null}}"#),
        Err(TAILSCALE_OFF)
    );
}

#[test]
fn the_certificate_chain_and_key_are_split_from_tailscale_output() {
    let output = "-----BEGIN CERTIFICATE-----\nA\n-----END CERTIFICATE-----\n-----BEGIN CERTIFICATE-----\nB\n-----END CERTIFICATE-----\n-----BEGIN EC PRIVATE KEY-----\nK\n-----END EC PRIVATE KEY-----\n";
    let (chain, key) = split_pem(output).unwrap_or_default();
    assert_eq!(chain.matches("BEGIN CERTIFICATE").count(), 2);
    assert!(!chain.contains("PRIVATE KEY"));
    assert!(key.starts_with("-----BEGIN EC PRIVATE KEY-----"));
    assert!(split_pem("-----BEGIN CERTIFICATE-----\nA\n").is_none());
}

#[test]
fn write_private_replaces_the_file() -> TestResult {
    let dir = std::env::temp_dir().join(format!("krad-tailnet-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let cert = dir.join("web.crt");
    write_private(&cert, b"first")?;
    write_private(&cert, b"second")?;
    assert_eq!(fs::read_to_string(&cert)?, "second");
    fs::remove_dir_all(&dir)?;
    Ok(())
}

#[cfg(unix)]
#[test]
fn write_private_keeps_the_key_from_other_users() -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = std::env::temp_dir().join(format!("krad-tailnet-mode-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let key = dir.join("web.key");
    write_private(&key, b"secret")?;
    assert_eq!(fs::metadata(&key)?.permissions().mode() & 0o777, 0o600);
    fs::remove_dir_all(&dir)
}
