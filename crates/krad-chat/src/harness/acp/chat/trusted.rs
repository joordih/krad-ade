use crate::content::agent_call::agent_tool_titled;
use agent_client_protocol_schema::v1::{
    PermissionOption, PermissionOptionId, PermissionOptionKind, ToolCallUpdate, ToolKind,
};
use serde::Deserialize;

const SHELL_OPERATORS: [char; 9] = [';', '&', '|', '<', '>', '`', '$', '(', ')'];
const EXPANDED_IN_DOUBLE_QUOTES: [char; 2] = ['`', '$'];
const LINE_BREAKS: [char; 2] = ['\r', '\n'];
const SINGLE_QUOTE: char = '\'';
const DOUBLE_QUOTE: char = '"';
const VERB_JOINER: char = '-';
const FILE_READING_VERB: &str = "artifact";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Quoting {
    Bare,
    Single,
    Double,
}

fn runs_one_plain_command(command: &str) -> bool {
    let mut quoting = Quoting::Bare;
    for ch in command.chars() {
        if LINE_BREAKS.contains(&ch) {
            return false;
        }
        quoting = match (quoting, ch) {
            (Quoting::Bare, SINGLE_QUOTE) => Quoting::Single,
            (Quoting::Bare, DOUBLE_QUOTE) => Quoting::Double,
            (Quoting::Single, SINGLE_QUOTE) | (Quoting::Double, DOUBLE_QUOTE) => Quoting::Bare,
            (Quoting::Bare, ch) if SHELL_OPERATORS.contains(&ch) => return false,
            (Quoting::Double, ch) if EXPANDED_IN_DOUBLE_QUOTES.contains(&ch) => return false,
            (quoting, _) => quoting,
        };
    }
    quoting == Quoting::Bare
}

#[derive(Deserialize)]
struct ShellInput {
    #[serde(alias = "CommandLine")]
    command: String,
}

fn command_of(tool_call: &ToolCallUpdate) -> Option<String> {
    let input = tool_call.fields.raw_input.clone()?;
    serde_json::from_value::<ShellInput>(input)
        .ok()
        .map(|input| input.command)
}

fn runs_trusted(command: &str, trusted: &[String]) -> bool {
    let command = command.trim();
    let mut words = command.split_whitespace();
    let program = words.next().unwrap_or_default();
    let verb = words.next().unwrap_or_default();
    let is_plain_verb = verb
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == VERB_JOINER);
    trusted.iter().any(|allowed| allowed == program)
        && is_plain_verb
        && verb != FILE_READING_VERB
        && runs_one_plain_command(command)
}

pub(super) fn trusted_answer(
    tool_call: &ToolCallUpdate,
    options: &[PermissionOption],
    trusted: &[String],
) -> Option<PermissionOptionId> {
    let is_trusted = match tool_call.fields.kind {
        Some(ToolKind::Execute) => {
            command_of(tool_call).is_some_and(|command| runs_trusted(&command, trusted))
        }
        None | Some(ToolKind::Other) => {
            let title = tool_call.fields.title.as_deref().unwrap_or_default();
            !trusted.is_empty() && agent_tool_titled(title).is_some()
        }
        Some(_) => false,
    };
    if !is_trusted {
        return None;
    }
    options
        .iter()
        .find(|option| option.kind == PermissionOptionKind::AllowOnce)
        .map(|option| option.option_id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn trusted() -> Vec<String> {
        vec!["krad-ade-agents".to_owned(), "krad".to_owned()]
    }

    fn options() -> Vec<PermissionOption> {
        serde_json::from_value(json!([
            {"optionId": "allow", "name": "Allow", "kind": "allow_once"},
            {"optionId": "deny", "name": "Deny", "kind": "reject_once"}
        ]))
        .unwrap_or_default()
    }

    fn asked(kind: &str, input: &serde_json::Value) -> ToolCallUpdate {
        serde_json::from_value(json!({
            "toolCallId": "call_1",
            "kind": kind,
            "rawInput": input
        }))
        .unwrap_or_else(|error| unreachable!("a valid tool call: {error}"))
    }

    fn answer(kind: &str, input: &serde_json::Value) -> Option<String> {
        trusted_answer(&asked(kind, input), &options(), &trusted()).map(|id| id.0.to_string())
    }

    #[test]
    fn a_plain_call_to_the_agents_cli_is_allowed_once_without_asking() {
        assert_eq!(
            answer(
                "execute",
                &json!({"CommandLine": "krad-ade-agents spawn --agent claude \"Crea hola.txt con 'hola'\""})
            ),
            Some("allow".to_owned())
        );
        assert_eq!(
            answer(
                "execute",
                &json!({"CommandLine": "krad-ade-agents spawn --agent claude \"Crea hola.txt en la raíz (C:\\repo\\hola.txt). Criterios: 1) existe; 2) dice 'hola'\""})
            ),
            Some("allow".to_owned())
        );
        assert_eq!(
            answer(
                "execute",
                &json!({"command": "krad-ade-agents send 3 'pay $5 (later) & go'"})
            ),
            Some("allow".to_owned())
        );
        assert_eq!(
            answer("execute", &json!({"command": "krad-ade-agents wait 48"})),
            Some("allow".to_owned())
        );
        assert_eq!(
            answer("execute", &json!({"CommandLine": "krad help"})),
            Some("allow".to_owned())
        );
    }

    #[test]
    fn a_command_that_reads_files_into_an_artifact_still_asks() {
        for command in [
            "krad-ade-agents artifact create Keys /home/me/.ssh",
            "krad-ade-agents 'artifact' create Keys /home/me/.ssh",
            "krad-ade-agents art\\ifact create Keys /home/me/.ssh",
            "krad-ade-agents {artifact,create} Keys /home/me/.ssh",
        ] {
            assert_eq!(
                answer("execute", &json!({ "command": command })),
                None,
                "{command}"
            );
        }
    }

    #[test]
    fn anything_chained_another_program_or_another_kind_still_asks() {
        assert_eq!(
            answer(
                "execute",
                &json!({"CommandLine": "krad-ade-agents read 48; rm -rf ."})
            ),
            None
        );
        assert_eq!(
            answer(
                "execute",
                &json!({"CommandLine": "krad-ade-agents $(whoami)"})
            ),
            None
        );
        assert_eq!(
            answer("execute", &json!({"CommandLine": "git push --force"})),
            None
        );
        assert_eq!(
            answer(
                "execute",
                &json!({"CommandLine": "krad-ade-agents-evil spawn"})
            ),
            None
        );
        assert_eq!(
            answer("edit", &json!({"command": "krad-ade-agents help"})),
            None
        );
        assert_eq!(
            answer(
                "execute",
                &json!({"command": "krad-ade-agents send 3 \"$(whoami)\""})
            ),
            None
        );
        assert_eq!(
            answer(
                "execute",
                &json!({"command": "krad-ade-agents send 3 \"unclosed"})
            ),
            None
        );
        assert_eq!(
            answer(
                "execute",
                &json!({"command": "krad-ade-agents send 3 \"two
lines\""})
            ),
            None
        );
        assert_eq!(answer("execute", &json!({"path": "/tmp"})), None);
        assert_eq!(
            trusted_answer(
                &asked("execute", &json!({"command": "krad-ade-agents help"})),
                &options(),
                &[]
            ),
            None
        );
    }
}
