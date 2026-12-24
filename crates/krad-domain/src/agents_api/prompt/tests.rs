use super::*;
use crate::{EnvironmentName, TerminalId};

fn agent() -> PromptAsker {
    PromptAsker::Agent {
        environment: EnvironmentName::new("main".to_owned()),
        terminal: TerminalId(4),
    }
}

fn choice(asker: PromptAsker) -> PromptSpec {
    PromptSpec {
        title: "Which branch?".to_owned(),
        detail: None,
        form: PromptForm::Choice {
            items: vec![
                PromptItem::new("main", "Main"),
                PromptItem::new("dev", "Dev"),
            ],
            allow_other: false,
        },
        timeout_secs: DEFAULT_PROMPT_TIMEOUT.as_secs(),
        when_nobody: WhenNobody::Wait,
        asker,
    }
}

#[test]
fn a_spec_is_checked_before_it_is_shown() {
    assert_eq!(choice(agent()).check(), Ok(()));
    let untitled = PromptSpec {
        title: " ".to_owned(),
        ..choice(agent())
    };
    assert_eq!(untitled.check(), Err(PromptRefusal::NoTitle));
    let long = PromptSpec {
        timeout_secs: MAX_PROMPT_TIMEOUT.as_secs() + 1,
        ..choice(agent())
    };
    assert_eq!(long.check(), Err(PromptRefusal::TooLong));
    let repeated = PromptSpec {
        form: PromptForm::Multi {
            items: vec![PromptItem::new("a", "A"), PromptItem::new("a", "A again")],
        },
        ..choice(agent())
    };
    assert_eq!(repeated.check(), Err(PromptRefusal::RepeatedItem));
}

#[test]
fn only_the_app_itself_may_ask_for_a_secret() {
    let secret = |asker| PromptSpec {
        form: PromptForm::Text {
            placeholder: None,
            value: None,
            secret: true,
        },
        ..choice(asker)
    };
    assert_eq!(
        secret(agent()).check(),
        Err(PromptRefusal::SecretFromOutside)
    );
    assert_eq!(secret(PromptAsker::Git).check(), Ok(()));
}

#[test]
fn a_reply_must_fit_the_prompt() {
    let spec = choice(agent());
    assert!(spec.accepts(&PromptReply::Chosen {
        id: "dev".to_owned()
    }));
    assert!(!spec.accepts(&PromptReply::Chosen {
        id: "prod".to_owned()
    }));
    assert!(!spec.accepts(&PromptReply::Other {
        text: "prod".to_owned()
    }));
    let open = PromptSpec {
        form: PromptForm::Choice {
            items: Vec::new(),
            allow_other: true,
        },
        ..choice(agent())
    };
    assert_eq!(open.check(), Ok(()));
    assert!(open.accepts(&PromptReply::Other {
        text: "prod".to_owned()
    }));
}

#[test]
fn a_spec_and_its_reply_have_their_wire_shape() -> Result<(), serde_json::Error> {
    let line = serde_json::to_string(&choice(agent()))?;
    assert_eq!(
        line,
        r#"{"title":"Which branch?","form":"choice","items":[{"id":"main","title":"Main"},{"id":"dev","title":"Dev"}],"allow_other":false,"timeout_secs":300,"when_nobody":"wait","asker":"agent","environment":"main","terminal":4}"#
    );
    let reply = PromptReply::Text {
        text: PromptText::new("hunter2".to_owned()),
    };
    assert_eq!(format!("{reply:?}"), "Text { text: [REDACTED] }");
    assert_eq!(
        serde_json::from_str::<PromptEnding>(r#""vanished""#)?,
        PromptEnding::Unknown
    );
    Ok(())
}
