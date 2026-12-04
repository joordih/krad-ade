use krad_domain::PairingPermission;
use krad_protocol::PairingCommand;

pub(crate) const fn needed_for_pairing(command: &PairingCommand) -> Option<PairingPermission> {
    match command {
        PairingCommand::RedeemPairingCode { .. } => None,
        PairingCommand::CreatePairingCode { .. }
        | PairingCommand::ListPairings
        | PairingCommand::RevokePairing { .. }
        | PairingCommand::Unknown => Some(PairingPermission::Admin),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listing_pairings_needs_admin() {
        assert_eq!(
            needed_for_pairing(&PairingCommand::ListPairings),
            Some(PairingPermission::Admin)
        );
    }
}
