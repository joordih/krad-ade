use krad_domain::{PromptEnding, PromptOutcome, PromptReply, PromptSpec};
use serde::{Deserialize, Serialize};

use crate::hosts::PromptId;

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum PromptCommand {
    Raise {
        spec: Box<PromptSpec>,
    },
    Answer {
        prompt: PromptId,
        reply: PromptReply,
    },
    AnswerSecret {
        prompt: PromptId,
        reply: PromptReply,
    },
    Cancel {
        prompt: PromptId,
    },
    #[cfg_attr(feature = "ts", ts(skip))]
    #[serde(other)]
    Unknown,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PendingPrompt {
    pub prompt: PromptId,
    pub spec: PromptSpec,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PromptEnded {
    pub prompt: PromptId,
    pub ending: PromptEnding,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PromptSettled {
    pub prompt: PromptId,
    pub outcome: PromptOutcome,
}
