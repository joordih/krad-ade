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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    ThisComputer,
    Tailnet,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Order {
    Report,
    TurnOn(Place),
    TurnOff,
    Invite,
    Forget(InstallId),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Reach {
    #[default]
    Unavailable,
    Off,
    Waiting(Place, String),
    Serving(Place, String),
}

impl Reach {
    pub(crate) fn place(&self) -> Option<Place> {
        match self {
            Self::Waiting(place, _) | Self::Serving(place, _) => Some(*place),
            Self::Unavailable | Self::Off => None,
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
    pub(crate) fn web_link(&self) -> String {
        format!("{}{PAIR_FRAGMENT}{}", self.address, self.code.expose())
    }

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
