use krad_domain::TargetKind;

use super::artifacts::ARTIFACT_FLAGS;
use super::request::FLAGS;
use super::variants::VARIANT_FLAGS;
use super::verb::Verb;
use crate::client::call;
use crate::discovery::ApiFile;
use crate::env::bus_env;
use crate::handle::Caller;
use crate::protocol::{Request, Response};

pub(super) const COMPLETION_VERB: &str = "completion";
pub(super) const COMPLETE_VERB: &str = "__complete";
const FLAG_MARK: char = '-';
const INTEGRATION: &str = "integration";
const LOCAL_VERBS: [&str; 3] = [INTEGRATION, COMPLETION_VERB, super::ask_user::ASK_USER_VERB];
const SHELLS: [&str; 3] = ["bash", "zsh", "fish"];
const USAGE: &str = "Usage: krad completion <bash|zsh|fish>";

const BASH: &str = r#"_krad() {
  local IFS=$'\n'
  COMPREPLY=($(command krad __complete "${COMP_WORDS[@]:1:COMP_CWORD}" 2>/dev/null))
}
complete -o default -F _krad krad krad-ade-agents
"#;

const ZSH: &str = r#"#compdef krad krad-ade-agents
_krad() {
  local -a replies
  replies=("${(@f)$(command krad __complete "${(@)words[2,CURRENT]}" 2>/dev/null)}")
  compadd -a replies
}
compdef _krad krad krad-ade-agents
"#;

const FISH: &str = "complete -c krad -c krad-ade-agents -f -a '(command krad __complete (commandline -opc)[2..-1] (commandline -ct))'\n";

const fn actions_of(verb: &str) -> &'static [&'static str] {
    match verb.as_bytes() {
        b"session" => &["create", "close"],
        b"agents" => &["list", "watch"],
        b"api" => &["info", "list", "describe", "call"],
        b"kraddie" => &[
            "list", "run", "remember", "memory", "chat", "share", "unshare",
        ],
        b"automation" => &["list", "run", "enable", "disable"],
        b"variants" => &["run", "status", "pick"],
        b"artifact" => &["create", "update", "read"],
        b"integration" => &["setup", "status", "remove"],
        b"completion" => &SHELLS,
        _ => &[],
    }
}

fn target_kind(verb: &str) -> Option<TargetKind> {
    match verb.parse::<Verb>().ok()? {
        Verb::Wait | Verb::Read | Verb::Send | Verb::Close => Some(TargetKind::Terminal),
        Verb::Changes | Verb::Diff => Some(TargetKind::Session),
        _ => None,
    }
}

fn starting<'a>(words: impl IntoIterator<Item = &'a str>, prefix: &str) -> Vec<String> {
    words
        .into_iter()
        .filter(|word| word.starts_with(prefix))
        .map(str::to_owned)
        .collect()
}

fn verbs() -> impl Iterator<Item = &'static str> {
    Verb::USAGE_ORDER
        .iter()
        .map(|verb| verb.name())
        .chain(LOCAL_VERBS)
}

fn remote_targets(kind: TargetKind, prefix: &str, api_file: Option<&ApiFile>) -> Vec<String> {
    let Some(bus) = bus_env(api_file) else {
        return Vec::new();
    };
    let Ok(from) = bus.terminal.parse::<Caller>() else {
        return Vec::new();
    };
    let request = Request::Complete {
        kinds: vec![kind],
        prefix: prefix.to_owned(),
    };
    match call(&bus.endpoint, &bus.token, &from, request) {
        Ok(Response::Completions(completions)) => completions
            .into_iter()
            .map(|completion| completion.value)
            .collect(),
        _ => Vec::new(),
    }
}

pub(super) fn completions(words: &[String], api_file: Option<&ApiFile>) -> Vec<String> {
    let current = words.last().map_or("", String::as_str);
    let before: Vec<&str> = words
        .iter()
        .take(words.len().saturating_sub(1))
        .map(String::as_str)
        .collect();
    let Some(verb) = before.first().copied() else {
        return starting(verbs(), current);
    };
    if current.starts_with(FLAG_MARK) {
        if verb == INTEGRATION {
            return starting(crate::integration::INTEGRATION_VERB_FLAGS, current);
        }
        if verb == super::ask_user::ASK_USER_VERB {
            return starting(super::ask_user::ASK_USER_FLAGS, current);
        }
        if verb == Verb::Artifact.name() {
            return starting(ARTIFACT_FLAGS, current);
        }
        return starting(FLAGS.into_iter().chain(VARIANT_FLAGS), current);
    }
    let positional = before
        .iter()
        .skip(1)
        .filter(|word| !word.starts_with(FLAG_MARK))
        .count();
    let actions = actions_of(verb);
    if positional == 0 && !actions.is_empty() {
        return starting(actions.iter().copied(), current);
    }
    match target_kind(verb) {
        Some(kind) if positional == 0 => remote_targets(kind, current, api_file),
        _ => Vec::new(),
    }
}

pub(super) fn script(shell: Option<&str>) -> Result<&'static str, &'static str> {
    match shell {
        Some("bash") => Ok(BASH),
        Some("zsh") => Ok(ZSH),
        Some("fish") => Ok(FISH),
        _ => Err(USAGE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &[&str]) -> Vec<String> {
        text.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn the_first_word_completes_to_a_verb_and_later_ones_to_actions_or_flags() {
        let verbs = completions(&words(&["wa"]), None);
        assert_eq!(verbs, ["wait"]);
        assert!(completions(&words(&[""]), None).contains(&"integration".to_owned()));
        assert_eq!(completions(&words(&["api", "d"]), None), ["describe"]);
        assert_eq!(
            completions(&words(&["integration", "setup", "--dry"]), None),
            ["--dry-run"]
        );
        assert_eq!(
            completions(&words(&["close", "--remove"]), None),
            ["--remove-worktree"]
        );
        assert_eq!(
            completions(&words(&["artifact", "update", "1", "--re"]), None),
            ["--remove"]
        );
        assert_eq!(completions(&words(&["completion", "z"]), None), ["zsh"]);
        assert_eq!(
            completions(&words(&["api", "list", "x"]), None),
            Vec::<String>::new()
        );
    }

    #[test]
    fn every_shell_gets_a_script_that_calls_back_into_krad() {
        for shell in SHELLS {
            assert!(script(Some(shell)).is_ok_and(|text| text.contains(COMPLETE_VERB)));
        }
        assert_eq!(script(Some("tcsh")), Err(USAGE));
    }
}
