use agent_client_protocol_schema::v1::{
    AuthAccount, AuthState, AuthStatusResponse, AuthStatusUpdateNotification,
};
use krad_domain::{AcpAccount, AcpAuthState, AcpAuthStatus};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcpAuthInfo {
    pub status: Option<AcpAuthStatus>,
    pub can_logout: bool,
}

pub(crate) fn state_of(state: &AuthState) -> AcpAuthState {
    match state {
        AuthState::Authenticated => AcpAuthState::Authenticated,
        AuthState::Unauthenticated => AcpAuthState::Unauthenticated,
        AuthState::NotRequired => AcpAuthState::NotRequired,
        _ => AcpAuthState::Unknown,
    }
}

fn account_of(account: &AuthAccount) -> AcpAccount {
    AcpAccount {
        label: account.label.clone(),
        description: account.description.clone(),
        active: account.active,
        name: account.name.clone(),
        email: account.email.clone(),
        organization: account.organization.clone(),
    }
}

pub(crate) fn status_of(state: &AuthState, accounts: &[AuthAccount]) -> AcpAuthStatus {
    AcpAuthStatus {
        state: state_of(state),
        accounts: accounts.iter().map(account_of).collect(),
    }
}

pub(crate) fn response(response: &AuthStatusResponse) -> AcpAuthStatus {
    status_of(&response.state, &response.accounts)
}

pub(crate) fn update(notification: &AuthStatusUpdateNotification) -> AcpAuthStatus {
    status_of(&notification.state, &notification.accounts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unknown_states_and_accounts_are_read_without_leaking_personal_data() {
        let status: AuthStatusResponse = serde_json::from_value(json!({
            "state": "_future",
            "accounts": [{
                "label": "Claude Max",
                "description": "Subscription",
                "active": true,
                "name": "Ada Lovelace",
                "email": "ada@example.test",
                "organization": "Analytical Engines"
            }]
        }))
        .unwrap_or_else(|error| unreachable!("the status reads: {error}"));
        let status = response(&status);
        assert_eq!(status.state, AcpAuthState::Unknown);
        assert_eq!(status.accounts.len(), 1);
        assert_eq!(status.accounts[0].label, "Claude Max");
        assert_eq!(status.accounts[0].active, Some(true));
        let shown = format!("{status:?}");
        for hidden in ["Ada Lovelace", "ada@example.test", "Analytical Engines"] {
            assert!(!shown.contains(hidden), "{shown}");
        }
        let empty = status_of(&AuthState::Unauthenticated, &[]);
        assert_eq!(empty.state, AcpAuthState::Unauthenticated);
        assert_eq!(empty.accounts, Vec::new());
    }
}
