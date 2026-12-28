use krad_domain::{
    DeviceName, InstallId, PairedDevice, PairingCode, PairingPermissions, PairingToken, Timestamp,
};
use krad_protocol::RequestId;
use krad_runtime::RuntimeHandle;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use super::connection::serve_connection;
use super::listener::{Listener, Stream};
use super::pairing_codes::{PairingCodes, Redeemed};
use crate::pairings::{authorize, pair, paired_devices, unpair};

const CONNECTION_THREAD: &str = "krad-runner-connection";
const REQUEST_SPACE_BITS: u32 = 32;
const MAX_UNPAIRED_CONNECTIONS: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct ConnectionKey(u64);

impl ConnectionKey {
    pub(crate) const fn first_request(self) -> RequestId {
        RequestId(self.0 << REQUEST_SPACE_BITS)
    }

    pub(crate) const fn owns(self, request: RequestId) -> bool {
        request.0 >> REQUEST_SPACE_BITS == self.0
    }
}

type Closer = Box<dyn Fn() + Send>;

#[derive(Debug, thiserror::Error)]
pub enum RedeemRefusal {
    #[error("that pairing code is unknown, used or expired")]
    UnknownCode,
    #[error("too many pairing codes were tried, wait a minute")]
    TooManyTries,
    #[error("the runtime could not keep the pairing")]
    NotKept(#[source] io::Error),
}

pub struct RuntimeServer {
    pub handle: RuntimeHandle,
    pub(crate) root: PathBuf,
    pub(crate) codes: PairingCodes,
    connections: AtomicU64,
    unpaired: Arc<AtomicUsize>,
    live: Mutex<HashMap<InstallId, HashMap<ConnectionKey, Closer>>>,
}

pub(crate) struct UnpairedSlot(Arc<AtomicUsize>);

impl Drop for UnpairedSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

impl RuntimeServer {
    #[must_use]
    pub fn new(handle: RuntimeHandle, root: &Path) -> Arc<Self> {
        Arc::new(Self {
            handle,
            root: root.to_owned(),
            codes: PairingCodes::default(),
            connections: AtomicU64::new(1),
            unpaired: Arc::new(AtomicUsize::new(0)),
            live: Mutex::new(HashMap::new()),
        })
    }

    pub(crate) fn try_admit_unpaired(&self) -> Option<UnpairedSlot> {
        self.unpaired
            .try_update(Ordering::AcqRel, Ordering::Acquire, |count| {
                (count < MAX_UNPAIRED_CONNECTIONS).then_some(count + 1)
            })
            .ok()
            .map(|_| UnpairedSlot(Arc::clone(&self.unpaired)))
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn serve<L: Listener>(self: &Arc<Self>, listener: &L) {
        loop {
            match listener.accept() {
                Ok(stream) => self.serve_stream(stream),
                Err(error) => tracing::debug!(%error, "a runtime connection was not accepted"),
            }
        }
    }

    pub fn serve_stream<S: Stream>(self: &Arc<Self>, stream: S) {
        let server = Arc::clone(self);
        let spawned = thread::Builder::new()
            .name(CONNECTION_THREAD.to_owned())
            .spawn(move || serve_connection(&server, stream));
        if let Err(error) = spawned {
            tracing::warn!(%error, "could not serve a runtime connection");
        }
    }

    /// # Errors
    ///
    /// Fails when the system random source fails.
    pub fn offer_pairing_code(
        &self,
        permissions: PairingPermissions,
    ) -> io::Result<(PairingCode, Timestamp)> {
        self.codes.offer(permissions)
    }

    #[must_use]
    pub fn devices(&self) -> Vec<PairedDevice> {
        paired_devices(&self.root)
    }

    pub(crate) fn next_key(&self) -> ConnectionKey {
        ConnectionKey(self.connections.fetch_add(1, Ordering::Relaxed))
    }

    fn live(&self) -> MutexGuard<'_, HashMap<InstallId, HashMap<ConnectionKey, Closer>>> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn admit(&self, install: &InstallId, key: ConnectionKey, stream: impl Stream) {
        self.live()
            .entry(install.clone())
            .or_default()
            .insert(key, Box::new(move || stream.close()));
    }

    #[must_use]
    pub fn authorize(&self, pairing: &krad_domain::Pairing) -> Option<PairingPermissions> {
        authorize(&self.root, pairing)
    }

    /// # Errors
    ///
    /// Refuses an unknown, used or expired code, any code while too many were tried, and a
    /// pairing that could not be written.
    pub fn redeem(
        &self,
        code: &PairingCode,
        install: &InstallId,
        device: DeviceName,
    ) -> Result<(PairingToken, PairingPermissions), RedeemRefusal> {
        let permissions = match self.codes.redeem(code) {
            Redeemed::Granted(permissions) => permissions,
            Redeemed::Unknown => return Err(RedeemRefusal::UnknownCode),
            Redeemed::TooManyTries => return Err(RedeemRefusal::TooManyTries),
        };
        let token = pair(&self.root, install, device, permissions.clone())
            .map_err(RedeemRefusal::NotKept)?;
        tracing::info!(install = install.as_str(), "paired a device with a code");
        Ok((token, permissions))
    }

    pub(crate) fn leave(&self, install: &InstallId, key: ConnectionKey) {
        let mut live = self.live();
        let Some(streams) = live.get_mut(install) else {
            return;
        };
        streams.remove(&key);
        if streams.is_empty() {
            live.remove(install);
        }
    }

    /// # Errors
    ///
    /// Fails when the pairing exists and cannot be removed.
    pub fn revoke(&self, install: &InstallId) -> io::Result<bool> {
        let removed = unpair(&self.root, install)?;
        let streams = self.live().remove(install).unwrap_or_default();
        for close in streams.values() {
            close();
        }
        tracing::info!(install = install.as_str(), "revoked a pairing");
        Ok(removed)
    }
}
