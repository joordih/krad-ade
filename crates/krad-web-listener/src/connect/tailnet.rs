#[cfg(not(windows))]
#[path = "tailnet/unix_programs.rs"]
mod programs;
#[cfg(windows)]
#[path = "tailnet/windows_programs.rs"]
mod programs;

mod command;
mod renewer;

use krad_host::{hide_console_window, private_file_options};
use serde::Deserialize;
use std::fs;
use std::io::{self, Write as _};
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use self::command::{cancelled, run};
pub(super) use self::renewer::CertRenewer;
use super::cancellation::Cancellation;
use crate::config::{TlsFiles, WebAccess};

const CERTIFICATE_FILE: &str = "web.crt";
const KEY_FILE: &str = "web.key";
const NO_TAILSCALE: &str = "Tailscale is not installed or not running on this computer";
const TAILSCALE_OFF: &str = "Tailscale is turned off on this computer; open it and connect";
const RENAMED: &str = "the tailnet name changed";
const RUNNING: &str = "Running";
const NO_TAILNET_NAME: &str = "Tailscale gave this computer no name or address on the tailnet; turn on MagicDNS and HTTPS certificates in the Tailscale admin console";
const NO_CERTIFICATE: &str = "Tailscale returned no certificate and key";
const PEM_BEGIN: &str = "-----BEGIN ";
const PEM_CERTIFICATE: &str = "-----BEGIN CERTIFICATE-----";
const PEM_PRIVATE_KEY: &str = "PRIVATE KEY";
const STDOUT: &str = "-";
const STATUS_LIMIT: Duration = Duration::from_secs(10);
const CERTIFICATE_LIMIT: Duration = Duration::from_mins(2);

#[derive(Deserialize)]
struct TailscaleStatus {
    #[serde(rename = "BackendState", default)]
    state: String,
    #[serde(rename = "Self")]
    me: TailscalePeer,
}

#[derive(Deserialize)]
struct TailscalePeer {
    #[serde(rename = "DNSName", default)]
    dns_name: String,
    #[serde(rename = "TailscaleIPs", default)]
    addresses: Option<Vec<IpAddr>>,
}

struct Tailnet {
    program: PathBuf,
    name: String,
    address: IpAddr,
}

fn tailnet_of(status: &[u8]) -> Result<(String, IpAddr), &'static str> {
    let status: TailscaleStatus = serde_json::from_slice(status).map_err(|_| NO_TAILNET_NAME)?;
    if status.state != RUNNING {
        return Err(TAILSCALE_OFF);
    }
    let name = status
        .me
        .dns_name
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let address = status
        .me
        .addresses
        .into_iter()
        .flatten()
        .find(IpAddr::is_ipv4);
    address
        .filter(|_| !name.is_empty())
        .map(|address| (name, address))
        .ok_or(NO_TAILNET_NAME)
}

fn tailscale(program: &Path) -> Command {
    let mut command = Command::new(program);
    hide_console_window(&mut command);
    command
}

fn tailnet(programs: &[PathBuf], cancel: &Cancellation) -> io::Result<Tailnet> {
    for program in programs {
        let status = run(
            tailscale(program).args(["status", "--json"]),
            STATUS_LIMIT,
            cancel,
        );
        let output = match status {
            Ok(output) if output.status.success() => output,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::Interrupted | io::ErrorKind::TimedOut
                ) =>
            {
                return Err(error);
            }
            Ok(_) | Err(_) => continue,
        };
        let (name, address) = tailnet_of(&output.stdout)
            .map_err(|problem| io::Error::new(io::ErrorKind::NotFound, problem))?;
        return Ok(Tailnet {
            program: program.clone(),
            name,
            address,
        });
    }
    Err(io::Error::new(io::ErrorKind::NotFound, NO_TAILSCALE))
}

fn split_pem(output: &str) -> Option<(&str, &str)> {
    let key_start = output
        .match_indices(PEM_BEGIN)
        .map(|(at, _)| at)
        .find(|&at| {
            output[at..]
                .lines()
                .next()
                .is_some_and(|line| line.contains(PEM_PRIVATE_KEY))
        })?;
    let (chain, key) = output.split_at(key_start);
    chain.contains(PEM_CERTIFICATE).then_some((chain, key))
}

fn write_private(path: &Path, contents: &str) -> io::Result<()> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("tls");
    let temp = path.with_file_name(format!(".{name}.tmp.{}", std::process::id()));
    let written = (|| {
        let mut file = private_file_options()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&temp)?;
        file.write_all(contents.as_bytes())?;
        file.sync_all()
    })();
    if let Err(error) = written {
        drop(fs::remove_file(&temp));
        return Err(error);
    }
    if let Err(error) = fs::rename(&temp, path) {
        drop(fs::remove_file(&temp));
        return Err(error);
    }
    Ok(())
}

fn renew_certificate(root: &Path, expected_name: &str, cancel: &Cancellation) -> io::Result<()> {
    let tailnet = tailnet(&programs::tailscale_programs(), cancel)?;
    if tailnet.name != expected_name {
        return Err(io::Error::new(io::ErrorKind::NotFound, RENAMED));
    }
    certificate(&tailnet, root, CERTIFICATE_LIMIT, cancel).map(drop)
}

fn certificate(
    tailnet: &Tailnet,
    root: &Path,
    limit: Duration,
    cancel: &Cancellation,
) -> io::Result<TlsFiles> {
    let files = TlsFiles {
        certificate: root.join(CERTIFICATE_FILE),
        key: root.join(KEY_FILE),
    };
    let output = run(
        tailscale(&tailnet.program)
            .args(["cert", "--cert-file", STDOUT, "--key-file", STDOUT])
            .arg(&tailnet.name),
        limit,
        cancel,
    )?;
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }
    let pem = String::from_utf8_lossy(&output.stdout);
    let (chain, key) = split_pem(&pem)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, NO_CERTIFICATE))?;
    if cancel.is_cancelled() {
        return Err(cancelled());
    }
    write_private(&files.certificate, chain)?;
    write_private(&files.key, key)?;
    Ok(files)
}

fn web_access_from(
    programs: &[PathBuf],
    root: &Path,
    limit: Duration,
    cancel: &Cancellation,
) -> io::Result<WebAccess> {
    let tailnet = tailnet(programs, cancel)?;
    let tls = certificate(&tailnet, root, limit, cancel)?;
    Ok(WebAccess {
        bind: SocketAddr::new(tailnet.address, super::WEB_PORT),
        tls: Some(tls),
        names: vec![tailnet.name],
    })
}

pub(super) fn tailnet_web_access(root: &Path, cancel: &Cancellation) -> io::Result<WebAccess> {
    web_access_from(
        &programs::tailscale_programs(),
        root,
        CERTIFICATE_LIMIT,
        cancel,
    )
}

#[cfg(test)]
mod tests;
