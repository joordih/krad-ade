use krad_domain::{AcpAgentId, AcpAuthStatus, AcpOffered, AgentPreset, Host, ModelOffer};
use serde::{Deserialize, Serialize};

use crate::spots::HarnessSpot;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ModelsOrigin {
    Listing,
    Chat,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum ModelsCommand {
    List {
        #[serde(default)]
        spot: HarnessSpot,
        harness: AgentPreset,
    },
    Keep {
        host: Host,
        harness: AgentPreset,
        models: Vec<ModelOffer>,
    },
    #[cfg_attr(feature = "ts", ts(skip))]
    #[serde(other)]
    Unknown,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ListedModels {
    pub host: Host,
    pub harness: AgentPreset,
    pub models: Vec<ModelOffer>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AcpOffers {
    pub host: Host,
    pub agent: AcpAgentId,
    pub listing: AcpListing,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "listing", rename_all = "snake_case")]
pub enum AcpListing {
    Listing,
    Waiting,
    Offered {
        offered: AcpOffered,
    },
    Failed {
        error: String,
    },
    NotInstalled,
    #[cfg_attr(feature = "ts", ts(skip))]
    #[serde(other)]
    Unknown,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AcpAuthShown {
    pub host: Host,
    pub agent: AcpAgentId,
    pub auth: AcpAuthListing,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "listing", rename_all = "snake_case")]
pub enum AcpAuthListing {
    Read {
        status: Option<AcpAuthStatus>,
        can_logout: bool,
    },
    Failed {
        error: String,
    },
    NotInstalled,
    #[cfg_attr(feature = "ts", ts(skip))]
    #[serde(other)]
    Unknown,
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ModelsSnapshot {
    #[serde(default)]
    pub listed: Vec<ListedModels>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Command, Event, EventKind, Seq};
    use krad_domain::{ContextSize, Effort, ModelSource};

    fn offer() -> ModelOffer {
        ModelOffer {
            value: "opus[1m]".to_owned(),
            name: "Opus".to_owned(),
            efforts: vec![Effort::High],
            source: Some(ModelSource::Plan {
                name: "Max".to_owned(),
                order: 1,
            }),
            context: Some(ContextSize::OneMillion),
            ..ModelOffer::default()
        }
    }

    #[test]
    fn a_kept_model_list_has_a_stable_wire_shape() -> serde_json::Result<()> {
        let command = Command::Models(ModelsCommand::Keep {
            host: Host::Local,
            harness: AgentPreset::Codex,
            models: Vec::new(),
        });
        let json = serde_json::to_string(&command)?;
        assert_eq!(
            json,
            r#"{"area":"models","verb":"keep","host":{"kind":"local"},"harness":"Codex","models":[]}"#
        );
        assert_eq!(serde_json::from_str::<Command>(&json)?, command);
        let newer: Command = serde_json::from_str(r#"{"area":"models","verb":"forget"}"#)?;
        assert_eq!(newer, Command::Models(ModelsCommand::Unknown));
        Ok(())
    }

    #[test]
    fn acp_auth_events_round_trip_and_unknown_listings_read_as_unknown() -> serde_json::Result<()> {
        let event = Event {
            seq: Seq(1),
            kind: EventKind::AcpAuth(AcpAuthShown {
                host: Host::Local,
                agent: "codex-acp".parse().map_err(serde::de::Error::custom)?,
                auth: AcpAuthListing::Read {
                    status: Some(krad_domain::AcpAuthStatus {
                        state: krad_domain::AcpAuthState::Authenticated,
                        accounts: vec![krad_domain::AcpAccount {
                            label: "Claude Max".to_owned(),
                            description: None,
                            active: Some(true),
                            name: None,
                            email: None,
                            organization: None,
                        }],
                    }),
                    can_logout: true,
                },
            }),
        };
        let json = serde_json::to_string(&event)?;
        assert_eq!(serde_json::from_str::<Event>(&json)?, event);
        let newer: AcpAuthListing = serde_json::from_str(r#"{"listing":"future"}"#)?;
        assert_eq!(newer, AcpAuthListing::Unknown);
        Ok(())
    }

    #[test]
    fn model_events_round_trip_with_their_offers() -> serde_json::Result<()> {
        let events = [
            EventKind::ModelsListed {
                listed: ListedModels {
                    host: Host::Local,
                    harness: AgentPreset::ClaudeCode,
                    models: vec![offer()],
                },
                origin: ModelsOrigin::Listing,
            },
            EventKind::ModelListFailed {
                host: Host::Local,
                harness: AgentPreset::Codex,
                error: "no app server".to_owned(),
            },
            EventKind::AcpOffers(AcpOffers {
                host: Host::Local,
                agent: "antigravity".parse().map_err(serde::de::Error::custom)?,
                listing: AcpListing::Offered {
                    offered: AcpOffered {
                        models: vec![offer()],
                        ..AcpOffered::default()
                    },
                },
            }),
        ];
        for kind in events {
            let event = Event { seq: Seq(1), kind };
            let json = serde_json::to_string(&event)?;
            assert_eq!(serde_json::from_str::<Event>(&json)?, event);
        }
        Ok(())
    }
}
