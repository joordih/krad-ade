use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum VoiceModel {
    #[default]
    Small,
    LargeTurbo,
}

impl VoiceModel {
    pub const ALL: [Self; 2] = [Self::Small, Self::LargeTurbo];

    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Small => "Whisper Small",
            Self::LargeTurbo => "Whisper Large v3 Turbo",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct MicrophoneName(String);

impl MicrophoneName {
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }
}

impl fmt::Display for MicrophoneName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct VoiceSettings {
    #[serde(default)]
    pub model: VoiceModel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub microphone: Option<MicrophoneName>,
}

impl VoiceSettings {
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_small_model_is_the_default_and_a_chosen_model_reads_back() -> serde_json::Result<()> {
        assert!(VoiceSettings::default().is_default());
        assert_eq!(VoiceSettings::default().model, VoiceModel::Small);
        let chosen = VoiceSettings {
            model: VoiceModel::LargeTurbo,
            microphone: None,
        };
        let text = serde_json::to_string(&chosen)?;
        assert_eq!(text, r#"{"model":"large_turbo"}"#);
        assert_eq!(serde_json::from_str::<VoiceSettings>(&text)?, chosen);
        assert_eq!(
            serde_json::from_str::<VoiceSettings>("{}")?,
            VoiceSettings::default()
        );
        Ok(())
    }

    #[test]
    fn a_chosen_microphone_reads_back_and_the_system_default_is_left_out() -> serde_json::Result<()>
    {
        let chosen = VoiceSettings {
            model: VoiceModel::Small,
            microphone: Some(MicrophoneName::new("USB Microphone")),
        };
        let text = serde_json::to_string(&chosen)?;
        assert_eq!(text, r#"{"model":"small","microphone":"USB Microphone"}"#);
        assert_eq!(serde_json::from_str::<VoiceSettings>(&text)?, chosen);
        assert!(!chosen.is_default());
        let text = serde_json::to_string(&VoiceSettings::default())?;
        assert_eq!(text, r#"{"model":"small"}"#);
        Ok(())
    }
}
