mod awake;
mod cancellation;
mod tailnet;

use krad_domain::{
    InstallId, PairedDevice, PairingCode, PairingPermission, PairingPermissions, Timestamp,
};
use krad_host::runner::ensure_private_dir;
use krad_runner::{RuntimeHandle, RuntimeServer};
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::Arc;

pub use cancellation::Cancellation;

use crate::config::{read_web_access, turn_off_web_access, write_web_access, WebAccess};
use crate::listener::{serve_web_access, ServedWebAccess};
use awake::{keep_awake_for_agents, KeptAwake};
use tailnet::{tailnet_web_access, CertRenewer};

const WEB_PORT: u16 = 7421;
const FOLDER: &str = "runtime";
const IS_OFF: &str = "Krad Connect is off";
const PHONE_PERMISSIONS: [PairingPermission; 3] = [
    PairingPermission::Read,
    PairingPermission::Answer,
    PairingPermission::Drive,
];

struct Serving {
    served: ServedWebAccess,
    address: String,
    _awake: KeptAwake,
    _renewer: Option<CertRenewer>,
}

pub struct Connect {
    server: Arc<RuntimeServer>,
    serving: Option<Serving>,
    problem: Option<String>,
    configured: Option<IpAddr>,
    turning_off: bool,
}

fn address_of(access: &WebAccess, bound: SocketAddr) -> String {
    match access.names.first().filter(|_| access.secure()) {
        Some(name) => format!("https://{name}:{}", bound.port()),
        None => format!("http://{bound}"),
    }
}

impl Connect {
    /// # Errors
    ///
    /// Fails when the folder of the pairings cannot be made private.
    pub fn new(runtime: RuntimeHandle, config: &Path) -> io::Result<Self> {
        let root = config.join(FOLDER);
        ensure_private_dir(&root)?;
        Ok(Self {
            server: RuntimeServer::new(runtime, &root),
            serving: None,
            problem: None,
            configured: None,
            turning_off: false,
        })
    }

    #[must_use]
    pub fn address(&self) -> Option<&str> {
        self.serving
            .as_ref()
            .map(|serving| serving.address.as_str())
    }

    #[must_use]
    pub fn machine(&self) -> Option<IpAddr> {
        self.serving
            .as_ref()
            .map(|serving| serving.served.address.ip())
            .filter(|machine| !machine.is_loopback())
    }

    #[must_use]
    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    pub fn resume(&mut self) {
        if self.serving.is_some() {
            return;
        }
        if self.turning_off {
            if let Err(error) = self.turn_off() {
                tracing::debug!(%error, "the web access settings still cannot be removed");
            }
            return;
        }
        self.configured = None;
        let resumed = read_web_access(self.server.root())
            .map_err(io::Error::other)
            .and_then(|saved| saved.map_or(Ok(()), |access| self.serve(&access)));
        self.problem = resumed.err().map(|error| error.to_string());
    }

    pub fn tailnet(
        &self,
    ) -> impl Fn(&Cancellation) -> io::Result<WebAccess> + Clone + Send + 'static {
        let root = self.server.root().to_owned();
        move |cancel| tailnet_web_access(&root, cancel)
    }

    /// # Errors
    ///
    /// Fails when the address cannot be saved or served.
    pub fn turn_on(&mut self, access: &WebAccess) -> io::Result<()> {
        write_web_access(self.server.root(), access).map_err(io::Error::other)?;
        self.turning_off = false;
        self.activate(access)
    }

    fn activate(&mut self, access: &WebAccess) -> io::Result<()> {
        let served = self.serve(access);
        self.problem = served.as_ref().err().map(ToString::to_string);
        served
    }

    #[must_use]
    pub fn is_local(&self) -> bool {
        self.configured.is_some_and(|ip| ip.is_loopback())
    }

    /// # Errors
    ///
    /// Fails when the local address cannot be saved or served.
    pub fn turn_on_local(&mut self) -> io::Result<()> {
        self.serve_local(WEB_PORT)
    }

    fn serve_local(&mut self, port: u16) -> io::Result<()> {
        let access = WebAccess {
            bind: SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            tls: None,
            names: Vec::new(),
        };
        self.turn_on(&access)
    }

    /// # Errors
    ///
    /// Fails when the saved settings cannot be removed.
    pub fn turn_off(&mut self) -> io::Result<()> {
        self.stop();
        self.configured = None;
        self.problem = None;
        let removed = turn_off_web_access(self.server.root()).map(drop);
        self.turning_off = removed.is_err();
        removed
    }

    /// # Errors
    ///
    /// Fails while nothing is served, or when no code could be made.
    pub fn invite(&self) -> io::Result<(PairingCode, Timestamp)> {
        if self.serving.is_none() {
            return Err(io::Error::new(io::ErrorKind::NotConnected, IS_OFF));
        }
        self.server
            .offer_pairing_code(PairingPermissions::from_iter(PHONE_PERMISSIONS))
    }

    #[must_use]
    pub fn devices(&self) -> Vec<PairedDevice> {
        self.server.devices()
    }

    /// # Errors
    ///
    /// Fails when the pairing exists and cannot be removed.
    pub fn forget(&self, install: &InstallId) -> io::Result<()> {
        self.server.revoke(install).map(drop)
    }

    fn stop(&mut self) {
        if let Some(serving) = self.serving.take() {
            serving.served.stop();
        }
    }

    fn serve(&mut self, access: &WebAccess) -> io::Result<()> {
        self.stop();
        self.configured = Some(access.bind.ip());
        let served = serve_web_access(access, &self.server).map_err(io::Error::other)?;
        let awake = match keep_awake_for_agents(self.server.handle.clone()) {
            Ok(awake) => awake,
            Err(error) => {
                served.stop();
                return Err(error);
            }
        };
        let renewer = access
            .tls
            .as_ref()
            .zip(access.names.first())
            .and_then(|(tls, name)| {
                CertRenewer::start(
                    self.server.root().to_owned(),
                    tls.certificate.clone(),
                    name.clone(),
                )
            });
        self.serving = Some(Serving {
            address: address_of(access, served.address),
            served,
            _awake: awake,
            _renewer: renewer,
        });
        Ok(())
    }
}

impl Drop for Connect {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests;
