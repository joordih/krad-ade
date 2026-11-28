use krad_domain::{snap_effort, Effort, EffortSnap, PermissionMode};
use serde::Serialize;

use crate::control::ModelOffer;

const PRINT_WITH_STDIN: &str = "-p=";
const OUTPUT_FORMAT_FLAG: &str = "--output-format";
const INPUT_FORMAT_FLAG: &str = "--input-format";
const STREAM_JSON: &str = "stream-json";
const MODEL_FLAG: &str = "--model";
const EFFORT_FLAG: &str = "--effort";
const MODE_FLAG: &str = "--mode";
const CONVERSATION_FLAG: &str = "--conversation";
const SKIP_PERMISSIONS_FLAG: &str = "--dangerously-skip-permissions";
const SETTINGS_FLAG: &str = "--settings";
const REGEX_SPECIAL: &str = r"\.^$|?*+()[]{}";
const REGEX_ESCAPE: char = '\\';
const REGEX_PLAIN_ARGUMENTS: &str = r" [^;&|<>`$()\r\n]*";
const ACCEPT_EDITS_MODE: &str = "accept-edits";
const PLAN_MODE: &str = "plan";
const AUTO_MODE: &str = "auto";
const EFFORT_LOW: &str = "low";
const EFFORT_MEDIUM: &str = "medium";
const EFFORT_HIGH: &str = "high";
const EFFORT_EXTRA_HIGH: &str = "xhigh";
const EFFORT_MAX: &str = "max";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Launch {
    pub(super) model: Option<String>,
    pub(super) effort: Option<Effort>,
    pub(super) mode: Option<PermissionMode>,
    pub(super) conversation: Option<String>,
    pub(super) trusted: Vec<String>,
}

#[derive(Serialize)]
struct Permissions {
    allow: Vec<String>,
}

#[derive(Serialize)]
struct SessionSettings {
    permissions: Permissions,
}

fn escaped_for_regex(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        if REGEX_SPECIAL.contains(ch) {
            escaped.push(REGEX_ESCAPE);
        }
        escaped.push(ch);
    }
    escaped
}

fn command_rules(program: &str) -> [String; 2] {
    [
        format!("command({program})"),
        format!(
            "command(regex:{}{REGEX_PLAIN_ARGUMENTS})",
            escaped_for_regex(program)
        ),
    ]
}

fn session_settings(trusted: &[String]) -> serde_json::Result<Option<String>> {
    if trusted.is_empty() {
        return Ok(None);
    }
    let settings = SessionSettings {
        permissions: Permissions {
            allow: trusted
                .iter()
                .flat_map(|program| command_rules(program))
                .collect(),
        },
    };
    serde_json::to_string(&settings).map(Some)
}

impl Launch {
    pub(super) fn fitted_to(&self, models: &[ModelOffer]) -> Self {
        let offer = self
            .model
            .as_deref()
            .and_then(|model| models.iter().find(|offer| offer.answers_to(model)));
        let (Some(offer), Some(effort)) = (offer, self.effort) else {
            return self.clone();
        };
        if offer.efforts.is_empty() {
            return Self {
                effort: None,
                ..self.clone()
            };
        }
        let effort = match snap_effort(Some(effort), &offer.efforts) {
            EffortSnap::Kept => Some(effort),
            EffortSnap::Moved { to, .. } => Some(to),
            EffortSnap::Dropped(_) => offer.default_effort,
        };
        Self {
            model: Some(offer.value.clone()),
            effort,
            ..self.clone()
        }
    }
}

enum Permission {
    Mode(&'static str),
    SkipAll,
}

const fn permission(mode: PermissionMode) -> Option<Permission> {
    match mode {
        PermissionMode::Manual => None,
        PermissionMode::AcceptEdits => Some(Permission::Mode(ACCEPT_EDITS_MODE)),
        PermissionMode::Plan => Some(Permission::Mode(PLAN_MODE)),
        PermissionMode::Auto => Some(Permission::Mode(AUTO_MODE)),
        PermissionMode::DontAsk | PermissionMode::BypassPermissions => Some(Permission::SkipAll),
    }
}

const fn effort_level(effort: Effort) -> &'static str {
    match effort {
        Effort::Minimal | Effort::Low => EFFORT_LOW,
        Effort::Medium => EFFORT_MEDIUM,
        Effort::High => EFFORT_HIGH,
        Effort::ExtraHigh => EFFORT_EXTRA_HIGH,
        Effort::Max | Effort::Ultra => EFFORT_MAX,
    }
}

impl Launch {
    pub(super) fn args(&self) -> serde_json::Result<Vec<String>> {
        let settings = session_settings(&self.trusted)?;
        let mut args: Vec<&str> = vec![
            PRINT_WITH_STDIN,
            OUTPUT_FORMAT_FLAG,
            STREAM_JSON,
            INPUT_FORMAT_FLAG,
            STREAM_JSON,
        ];
        if let Some(model) = self.model.as_deref() {
            args.extend([MODEL_FLAG, model]);
        }
        if let Some(effort) = self.effort {
            args.extend([EFFORT_FLAG, effort_level(effort)]);
        }
        match self.mode.and_then(permission) {
            Some(Permission::Mode(mode)) => args.extend([MODE_FLAG, mode]),
            Some(Permission::SkipAll) => args.push(SKIP_PERMISSIONS_FLAG),
            None => {}
        }
        if let Some(settings) = settings.as_deref() {
            args.extend([SETTINGS_FLAG, settings]);
        }
        if let Some(conversation) = self.conversation.as_deref() {
            args.extend([CONVERSATION_FLAG, conversation]);
        }
        Ok(args.into_iter().map(str::to_owned).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_chat_streams_json_both_ways_and_names_nothing_else() -> serde_json::Result<()> {
        assert_eq!(
            Launch::default().args()?,
            [
                "-p=",
                "--output-format",
                "stream-json",
                "--input-format",
                "stream-json"
            ]
        );
        Ok(())
    }

    #[test]
    fn a_resumed_chat_passes_its_model_effort_mode_and_conversation() -> serde_json::Result<()> {
        let launch = Launch {
            model: Some("gemini-3.8-flash-low".to_owned()),
            effort: Some(Effort::Ultra),
            mode: Some(PermissionMode::AcceptEdits),
            conversation: Some("055e939b".to_owned()),
            trusted: Vec::new(),
        };
        assert_eq!(
            launch.args()?[5..],
            [
                "--model",
                "gemini-3.8-flash-low",
                "--effort",
                "max",
                "--mode",
                "accept-edits",
                "--conversation",
                "055e939b"
            ]
        );
        Ok(())
    }

    #[test]
    fn asking_for_nothing_skips_every_permission_and_manual_keeps_the_default(
    ) -> serde_json::Result<()> {
        let skip = Launch {
            mode: Some(PermissionMode::BypassPermissions),
            ..Launch::default()
        };
        assert_eq!(skip.args()?[5..], ["--dangerously-skip-permissions"]);
        let manual = Launch {
            mode: Some(PermissionMode::Manual),
            ..Launch::default()
        };
        assert_eq!(manual.args()?.len(), 5);
        Ok(())
    }

    #[test]
    fn an_effort_is_snapped_to_one_the_model_takes_and_a_variant_launches_as_its_base() {
        let flash = ModelOffer {
            value: "gemini-3.8-flash".to_owned(),
            efforts: vec![Effort::Low, Effort::Medium, Effort::High],
            default_effort: Some(Effort::Medium),
            aliases: vec!["gemini-3.8-flash-low".to_owned()],
            ..ModelOffer::default()
        };
        let opus = ModelOffer {
            value: "claude-opus-4-6-thinking".to_owned(),
            ..ModelOffer::default()
        };
        let models = [flash, opus];
        let fitted = |model: Option<&str>, effort| {
            let launch = Launch {
                model: model.map(str::to_owned),
                effort,
                ..Launch::default()
            }
            .fitted_to(&models);
            (launch.model, launch.effort)
        };
        let flash = || Some("gemini-3.8-flash".to_owned());
        assert_eq!(
            fitted(Some("gemini-3.8-flash"), Some(Effort::High)),
            (flash(), Some(Effort::High))
        );
        assert_eq!(
            fitted(Some("gemini-3.8-flash"), Some(Effort::ExtraHigh)),
            (flash(), Some(Effort::High))
        );
        assert_eq!(
            fitted(Some("gemini-3.8-flash-low"), Some(Effort::High)),
            (flash(), Some(Effort::High))
        );
        assert_eq!(
            fitted(Some("gemini-3.8-flash-low"), None),
            (Some("gemini-3.8-flash-low".to_owned()), None)
        );
        assert_eq!(
            fitted(Some("claude-opus-4-6-thinking"), Some(Effort::High)),
            (Some("claude-opus-4-6-thinking".to_owned()), None)
        );
        assert_eq!(
            fitted(Some("unlisted"), Some(Effort::Low)),
            (Some("unlisted".to_owned()), Some(Effort::Low))
        );
        assert_eq!(fitted(None, Some(Effort::Low)), (None, Some(Effort::Low)));
    }

    #[test]
    fn trusted_programs_are_allowed_for_this_session_only() -> serde_json::Result<()> {
        let launch = Launch {
            trusted: vec!["krad-ade-agents".to_owned()],
            ..Launch::default()
        };
        assert_eq!(
            launch.args()?[5..],
            [
                "--settings",
                r#"{"permissions":{"allow":["command(krad-ade-agents)","command(regex:krad-ade-agents [^;&|<>`$()\\r\\n]*)"]}}"#
            ]
        );
        Ok(())
    }

    #[test]
    fn a_program_name_is_matched_literally_inside_its_regex_rule() {
        assert_eq!(
            command_rules("krad-ade-agents.exe"),
            [
                "command(krad-ade-agents.exe)",
                r"command(regex:krad-ade-agents\.exe [^;&|<>`$()\r\n]*)"
            ]
        );
    }

    #[test]
    fn a_trusted_program_s_rule_leaves_out_every_way_to_chain_or_redirect_a_command() {
        let [_, rule] = command_rules("krad-ade-agents");
        let left_out = rule
            .strip_prefix("command(regex:krad-ade-agents [^")
            .and_then(|rest| rest.strip_suffix("]*)"))
            .unwrap_or_default();
        for control in [";", "&", "|", "<", ">", "`", "$", "(", ")", r"\r", r"\n"] {
            assert!(
                left_out.contains(control),
                "{control} is not left out of {rule}"
            );
        }
    }
}
