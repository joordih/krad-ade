use krad_domain::{
    PromptEnding, PromptForm, PromptItem, PromptOutcome, PromptReply, WhenNobody,
    DEFAULT_PROMPT_TIMEOUT,
};

use super::exit::Exit;
use crate::protocol::PromptRequest;

pub(super) const ASK_USER_VERB: &str = "ask-user";
const FLAG_DETAIL: &str = "--detail";
const FLAG_CHOICE: &str = "--choice";
const FLAG_OTHER: &str = "--other";
const FLAG_MULTI: &str = "--multi";
const FLAG_TIMEOUT: &str = "--timeout";
const FLAG_FAIL_WHEN_NOBODY: &str = "--fail-when-nobody";
pub(super) const FLAG_JSON: &str = "--json";
pub(super) const ASK_USER_FLAGS: [&str; 7] = [
    FLAG_DETAIL,
    FLAG_CHOICE,
    FLAG_OTHER,
    FLAG_MULTI,
    FLAG_TIMEOUT,
    FLAG_FAIL_WHEN_NOBODY,
    FLAG_JSON,
];
const TITLE_SEPARATOR: char = '=';
pub(super) const USAGE: &str = "Usage: krad ask-user <question> [--detail TEXT] [--choice ID[=TITLE]]... [--other] [--multi] [--timeout SECS] [--fail-when-nobody] [--json]";
const PICKED_SEPARATOR: &str = "\n";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Shape {
    #[default]
    Single,
    Several,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Others {
    #[default]
    Refused,
    Allowed,
}

fn item(given: &str) -> PromptItem {
    match given.split_once(TITLE_SEPARATOR) {
        Some((id, title)) => PromptItem::new(id, title),
        None => PromptItem::new(given, given),
    }
}

pub(super) fn ask_user_request(args: &[String]) -> Option<(PromptRequest, bool)> {
    let mut title: Option<String> = None;
    let mut detail = None;
    let mut items = Vec::new();
    let mut shape = Shape::default();
    let mut others = Others::default();
    let mut timeout_secs = DEFAULT_PROMPT_TIMEOUT.as_secs();
    let mut when_nobody = WhenNobody::Wait;
    let mut json = false;
    let mut words = args.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            FLAG_DETAIL => detail = Some(words.next()?.clone()),
            FLAG_CHOICE => items.push(item(words.next()?)),
            FLAG_OTHER => others = Others::Allowed,
            FLAG_MULTI => shape = Shape::Several,
            FLAG_TIMEOUT => timeout_secs = words.next()?.parse().ok()?,
            FLAG_FAIL_WHEN_NOBODY => when_nobody = WhenNobody::Fail,
            FLAG_JSON => json = true,
            text if title.is_none() => title = Some(text.to_owned()),
            _ => return None,
        }
    }
    let form = match (items.is_empty(), shape, others) {
        (true, Shape::Single, _) => PromptForm::Text {
            placeholder: None,
            value: None,
            secret: false,
        },
        (_, Shape::Several, Others::Refused) => PromptForm::Multi { items },
        (_, Shape::Single, others) => PromptForm::Choice {
            items,
            allow_other: others == Others::Allowed,
        },
        (_, Shape::Several, Others::Allowed) => return None,
    };
    Some((
        PromptRequest {
            title: title?,
            detail,
            form,
            timeout_secs,
            when_nobody,
        },
        json,
    ))
}

pub(super) const fn exit_of(ending: PromptEnding) -> Exit {
    match ending {
        PromptEnding::Answered => Exit::Ok,
        PromptEnding::Timeout => Exit::TimedOut,
        PromptEnding::NoClient => Exit::Bus,
        PromptEnding::Unsupported => Exit::Refused,
        PromptEnding::Cancelled => Exit::Cancelled,
        PromptEnding::Busy | PromptEnding::Failed | PromptEnding::Unknown => Exit::Failed,
    }
}

pub(super) fn render_outcome(outcome: &PromptOutcome) -> String {
    match outcome {
        PromptOutcome::Answered { reply } => match reply {
            PromptReply::Text { text } => text.expose().to_owned(),
            PromptReply::Chosen { id } => id.clone(),
            PromptReply::Other { text } => text.clone(),
            PromptReply::Picked { ids } => ids.join(PICKED_SEPARATOR),
        },
        PromptOutcome::Ended { ending } => ending.name().to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn a_question_alone_asks_for_text_and_choices_make_a_choice() {
        let Some((text, false)) = ask_user_request(&args(&["Which name?"])) else {
            unreachable!("a question alone is a text prompt");
        };
        assert!(matches!(text.form, PromptForm::Text { secret: false, .. }));
        let Some((choice, true)) = ask_user_request(&args(&[
            "Deploy?",
            "--choice",
            "yes=Deploy now",
            "--choice",
            "no",
            "--other",
            "--timeout",
            "60",
            "--fail-when-nobody",
            "--json",
        ])) else {
            unreachable!("a choice prompt");
        };
        assert_eq!(choice.timeout_secs, 60);
        assert_eq!(choice.when_nobody, WhenNobody::Fail);
        assert_eq!(
            choice.form,
            PromptForm::Choice {
                items: vec![
                    PromptItem::new("yes", "Deploy now"),
                    PromptItem::new("no", "no")
                ],
                allow_other: true,
            }
        );
        assert!(ask_user_request(&args(&["--multi", "--other", "x"])).is_none());
        assert!(ask_user_request(&args(&[])).is_none());
    }

    #[test]
    fn every_ending_has_its_exit_code() {
        assert_eq!(exit_of(PromptEnding::Answered).code(), 0);
        assert_eq!(exit_of(PromptEnding::NoClient).code(), 2);
        assert_eq!(exit_of(PromptEnding::Timeout).code(), 3);
        assert_eq!(exit_of(PromptEnding::Unsupported).code(), 5);
        assert_eq!(exit_of(PromptEnding::Failed).code(), 7);
        assert_eq!(exit_of(PromptEnding::Cancelled).code(), 9);
    }
}
