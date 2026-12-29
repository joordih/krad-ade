use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;

const REDACTED: &str = "[REDACTED]";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum AcpAuthState {
    Authenticated,
    Unauthenticated,
    NotRequired,
    #[default]
    Unknown,
}

impl<'de> Deserialize<'de> for AcpAuthState {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Ok(match text.as_str() {
            "authenticated" => Self::Authenticated,
            "unauthenticated" => Self::Unauthenticated,
            "not_required" => Self::NotRequired,
            _ => Self::Unknown,
        })
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AcpAccount {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization: Option<String>,
}

impl fmt::Debug for AcpAccount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hidden = |value: &Option<String>| value.as_ref().map(|_| REDACTED);
        formatter
            .debug_struct("AcpAccount")
            .field("label", &self.label)
            .field("description", &self.description)
            .field("active", &self.active)
            .field("name", &hidden(&self.name))
            .field("email", &hidden(&self.email))
            .field("organization", &hidden(&self.organization))
            .finish()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AcpAuthStatus {
    pub state: AcpAuthState,
    #[serde(default)]
    pub accounts: Vec<AcpAccount>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unknown_states_read_as_unknown() {
        for value in [
            "authenticated",
            "unauthenticated",
            "not_required",
            "unknown",
        ] {
            let read: Result<AcpAuthState, _> = serde_json::from_value(json!(value));
            assert!(read.is_ok(), "{value}");
        }
        let future: Result<AcpAuthState, _> = serde_json::from_value(json!("_future"));
        assert_eq!(future.ok(), Some(AcpAuthState::Unknown));
        let other: Result<AcpAuthState, _> = serde_json::from_value(json!("retired"));
        assert_eq!(other.ok(), Some(AcpAuthState::Unknown));
    }

    #[test]
    fn account_debug_redacts_personal_data() {
        let account = AcpAccount {
            label: "Claude Max".to_owned(),
            description: Some("Subscription".to_owned()),
            active: Some(true),
            name: Some("Ada Lovelace".to_owned()),
            email: Some("ada@example.test".to_owned()),
            organization: Some("Analytical Engines".to_owned()),
        };
        let shown = format!("{account:?}");
        assert!(shown.contains("Claude Max"));
        assert!(shown.contains(REDACTED));
        for hidden in ["Ada Lovelace", "ada@example.test", "Analytical Engines"] {
            assert!(!shown.contains(hidden), "{shown}");
        }
    }
}
