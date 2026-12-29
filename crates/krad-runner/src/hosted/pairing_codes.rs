use krad_domain::{PairingCode, PairingPermissions, Timestamp};
use krad_host::new_pairing_code;
use std::collections::{HashMap, VecDeque};
use std::io;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

const CODE_LIFETIME: Duration = Duration::from_mins(10);
const FAILED_TRIES_WINDOW: Duration = Duration::from_mins(1);
const MAX_FAILED_TRIES: usize = 10;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Redeemed {
    Granted(PairingPermissions),
    Unknown,
    TooManyTries,
}

struct Offered {
    permissions: PairingPermissions,
    until: Instant,
}

#[derive(Default)]
struct Ledger {
    offered: HashMap<PairingCode, Offered>,
    failed: VecDeque<Instant>,
}

impl Ledger {
    fn forget_old_failures(&mut self, now: Instant) {
        while self
            .failed
            .front()
            .is_some_and(|tried| now.duration_since(*tried) > FAILED_TRIES_WINDOW)
        {
            self.failed.pop_front();
        }
    }
}

#[derive(Default)]
pub(crate) struct PairingCodes {
    ledger: Mutex<Ledger>,
}

impl PairingCodes {
    fn ledger(&self) -> MutexGuard<'_, Ledger> {
        self.ledger.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn offer(
        &self,
        permissions: PairingPermissions,
    ) -> io::Result<(PairingCode, Timestamp)> {
        self.offer_with(permissions, new_pairing_code)
    }

    fn offer_with(
        &self,
        permissions: PairingPermissions,
        fresh_code: impl FnOnce() -> io::Result<PairingCode>,
    ) -> io::Result<(PairingCode, Timestamp)> {
        let code = fresh_code()?;
        let now = Instant::now();
        let mut ledger = self.ledger();
        ledger.offered.retain(|_, offer| offer.until > now);
        ledger.offered.insert(
            code.clone(),
            Offered {
                permissions,
                until: now + CODE_LIFETIME,
            },
        );
        Ok((code, Timestamp::from(SystemTime::now() + CODE_LIFETIME)))
    }

    pub(crate) fn redeem(&self, code: &PairingCode) -> Redeemed {
        let now = Instant::now();
        let mut ledger = self.ledger();
        ledger.forget_old_failures(now);
        if ledger.failed.len() >= MAX_FAILED_TRIES {
            return Redeemed::TooManyTries;
        }
        match ledger.offered.remove(code) {
            Some(offer) if offer.until > now => Redeemed::Granted(offer.permissions),
            _ => {
                ledger.failed.push_back(now);
                Redeemed::Unknown
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::PairingPermission;

    #[test]
    fn a_pairing_code_is_redeemed_once_with_the_permissions_it_was_made_with() -> io::Result<()> {
        let codes = PairingCodes::default();
        let read: PairingPermissions = [PairingPermission::Read].into_iter().collect();
        let (code, _) = codes.offer(read.clone())?;
        assert_eq!(codes.redeem(&code), Redeemed::Granted(read));
        assert_eq!(codes.redeem(&code), Redeemed::Unknown);
        Ok(())
    }

    #[test]
    fn a_failed_random_source_offers_no_code() {
        let codes = PairingCodes::default();
        let broken = || Err(io::ErrorKind::PermissionDenied.into());
        let refused = codes.offer_with(PairingPermissions::all(), broken);
        assert_eq!(
            refused.err().map(|error| error.kind()),
            Some(io::ErrorKind::PermissionDenied)
        );
        assert!(codes.ledger().offered.is_empty());
    }

    #[test]
    fn too_many_wrong_codes_lock_out_even_a_right_one() -> Result<(), Box<dyn std::error::Error>> {
        let codes = PairingCodes::default();
        let (code, _) = codes.offer(PairingPermissions::all())?;
        let wrong: PairingCode = "AAAAAAAA".parse()?;
        for _ in 0..MAX_FAILED_TRIES {
            assert_eq!(codes.redeem(&wrong), Redeemed::Unknown);
        }
        assert_eq!(codes.redeem(&code), Redeemed::TooManyTries);
        Ok(())
    }
}
