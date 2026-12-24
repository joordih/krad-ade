#[cfg(unix)]
mod serving;
#[cfg(not(unix))]
#[path = "connect/unavailable.rs"]
mod serving;

use krad_domain::{InstallId, PairedDevice, PairingCode, Timestamp};
pub(crate) use serving::Host;
use std::net::IpAddr;

const PAIR_FRAGMENT: &str = "/#pair=";
const MACHINE_FRAGMENT: &str = "&at=";
const APP_SCHEME: &str = "krad://";
const SCHEME_END: &str = "://";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Order {
    Report,
    TurnOn,
    TurnOff,
    Invite,
    Forget(InstallId),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Reach {
    #[default]
    Unavailable,
    Off,
    Waiting(String),
    Serving(String),
}

impl From<(Option<&str>, Option<&str>)> for Reach {
    fn from((address, problem): (Option<&str>, Option<&str>)) -> Self {
        match (address, problem) {
            (Some(address), _) => Self::Serving(address.to_owned()),
            (None, Some(problem)) => Self::Waiting(problem.to_owned()),
            (None, None) => Self::Off,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Status {
    pub(crate) reach: Reach,
    pub(crate) devices: Vec<PairedDevice>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Invite {
    pub(crate) address: String,
    pub(crate) machine: Option<IpAddr>,
    pub(crate) code: PairingCode,
    pub(crate) expires: Timestamp,
}

impl Invite {
    pub(crate) fn app_link(&self) -> String {
        let host = self
            .address
            .split_once(SCHEME_END)
            .map_or(self.address.as_str(), |(_, host)| host);
        let machine = self.machine.map_or_else(String::new, |machine| {
            format!("{MACHINE_FRAGMENT}{machine}")
        });
        format!(
            "{APP_SCHEME}{host}{PAIR_FRAGMENT}{}{machine}",
            self.code.expose()
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Update {
    Status(Status),
    Invited(Invite),
    Failed(String),
}

#[cfg(test)]
mod tests;
