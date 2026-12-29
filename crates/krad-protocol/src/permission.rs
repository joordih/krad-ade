use krad_domain::PairingPermission;

use crate::bus::BusCommand;
use crate::chats::ChatCommand;
use crate::cloud::CloudCommand;
use crate::command::Command;
use crate::hosts::HostCommand;
use crate::prompts::PromptCommand;
use crate::terminals::TerminalCommand;

impl Command {
    #[must_use]
    pub const fn permission(&self) -> PairingPermission {
        match self {
            Self::Runtime(_)
            | Self::Target(_)
            | Self::Terminal(TerminalCommand::Watch { .. } | TerminalCommand::Unwatch { .. })
            | Self::Artifact(_)
            | Self::Chat(ChatCommand::ReadImage { .. }) => PairingPermission::Read,
            Self::Bus(BusCommand::AnswerAsk { .. } | BusCommand::Answer { .. })
            | Self::Chat(
                ChatCommand::AnswerAsk { .. }
                | ChatCommand::AnswerQuestion { .. }
                | ChatCommand::ApprovePlan { .. },
            )
            | Self::Cloud(CloudCommand::AnswerPatch { .. })
            | Self::Prompt(
                PromptCommand::Answer { .. }
                | PromptCommand::AnswerSecret { .. }
                | PromptCommand::Cancel { .. },
            )
            | Self::Host(HostCommand::AnswerPrompt { .. }) => PairingPermission::Answer,
            Self::Settings(_) | Self::Runner(_) => PairingPermission::Admin,
            _ => PairingPermission::Drive,
        }
    }

    #[must_use]
    pub fn allowed(&self, allows: impl Fn(PairingPermission) -> bool) -> bool {
        allows(self.permission()) && self.also_needs().is_none_or(allows)
    }

    #[must_use]
    pub const fn also_needs(&self) -> Option<PairingPermission> {
        match self {
            Self::Prompt(PromptCommand::AnswerSecret { .. })
            | Self::Host(HostCommand::AnswerPrompt { .. }) => Some(PairingPermission::Drive),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AskId, RuntimeCommand, SettingsCommand};
    use krad_domain::{AskAnswer, ToolDecision};

    #[test]
    fn answering_an_ask_needs_answer_and_settings_need_admin() {
        let answer = Command::Bus(BusCommand::AnswerAsk {
            ask: AskId(1),
            decision: ToolDecision::Pass,
        });
        assert_eq!(answer.permission(), PairingPermission::Answer);
        assert_eq!(
            Command::Runtime(RuntimeCommand::Ping).permission(),
            PairingPermission::Read
        );
        let image = Command::Chat(ChatCommand::ReadImage {
            image: krad_domain::ChatImage {
                path: std::path::PathBuf::from("/runner/runtime/chat-images/1.png"),
                format: krad_domain::ImageFormat::Png,
            },
        });
        assert_eq!(image.permission(), PairingPermission::Read);
        assert_eq!(
            Command::Settings(SettingsCommand::Unknown).permission(),
            PairingPermission::Admin
        );
        let answered = Command::Bus(BusCommand::Answer {
            ask: AskId(1),
            answer: AskAnswer::Allow,
        });
        assert_eq!(answered.permission(), PairingPermission::Answer);
        let delete = Command::Chat(ChatCommand::DeleteAcpSession {
            environment: krad_domain::EnvironmentName::new("main".to_owned()),
            root: std::path::PathBuf::from("/work"),
            agent: "fake"
                .parse()
                .unwrap_or_else(|_| unreachable!("a valid agent id")),
            session: "sess_1"
                .parse()
                .unwrap_or_else(|_| unreachable!("a valid resume id")),
        });
        assert_eq!(delete.permission(), PairingPermission::Drive);
    }

    #[test]
    fn a_secret_answer_needs_answer_and_drive_together() {
        let secret = Command::Prompt(PromptCommand::AnswerSecret {
            prompt: crate::PromptId(1),
            reply: krad_domain::PromptReply::Text {
                text: krad_domain::PromptText::new("hunter2".to_owned()),
            },
        });
        let answer_only = |permission| permission == PairingPermission::Answer;
        let drive_only = |permission| permission == PairingPermission::Drive;
        let both = |permission| {
            matches!(
                permission,
                PairingPermission::Answer | PairingPermission::Drive
            )
        };
        assert!(!secret.allowed(answer_only));
        assert!(!secret.allowed(drive_only));
        assert!(secret.allowed(both));
        let plain = Command::Prompt(PromptCommand::Cancel {
            prompt: crate::PromptId(1),
        });
        assert!(plain.allowed(answer_only));
    }
}
