use super::*;
use crate::{features::chat::view, test_support::press};
use krad_domain::{EnvironmentName, QuestionOption, TerminalId};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

fn ask(kind: AskKind) -> ChatAsk {
    ChatAsk {
        chat: AgentRef {
            environment: EnvironmentName::new("local".into()),
            terminal: TerminalId(7),
        },
        ask: ChatAskId(5),
        kind,
        can_allow_always: true,
    }
}
fn question(multi_select: bool) -> Question {
    Question {
        text: "Which format?".into(),
        header: None,
        options: ["JSON", "Text"]
            .into_iter()
            .map(|name| QuestionOption {
                label: name.into(),
                description: None,
            })
            .collect(),
        multi_select,
    }
}
fn runtime<const PLAN: bool>() -> Runtime<State> {
    let mut rt = Runtime::new(
        State::default(),
        |s, _| {
            let request = if PLAN {
                ask(AskKind::Plan {
                    plan: "First\nSecond".into(),
                })
            } else {
                ask(AskKind::Questions(vec![question(true)]))
            };
            view(
                &s.home.chat,
                &[],
                true,
                None,
                std::slice::from_ref(&request),
            )
        },
        (720., 560.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}
#[test]
fn plan_requires_manual_confirmation_and_declines_with_feedback() {
    let request = ask(AskKind::Plan {
        plan: "First\nSecond".into(),
    });
    let mut rt = runtime::<true>();
    assert!(rt.find("chat-ask-5-Approve manually").is_none());
    press(&mut rt, "chat-ask-5-Approve plan…");
    assert!(rt.find("chat-ask-5-Approve manually").is_some());
    press(&mut rt, "chat-ask-5-Back");
    press(&mut rt, "chat-response-5-0");
    rt.key(KeyEvent {
        key: Key::Text("Revise".into()),
        mods: Mods::default(),
    });
    rt.frame(0.);
    assert!(rt.find("chat-ask-5-Request changes").is_some());
    assert!(rt.find("chat-ask-5-Approve plan…").is_none());
    for mode in [
        PermissionMode::Manual,
        PermissionMode::AcceptEdits,
        PermissionMode::Auto,
        PermissionMode::BypassPermissions,
    ] {
        assert_eq!(
            valid_answer(
                &request,
                &command(&request, AskAnswer::ApprovePlan { mode })
            ),
            mode == PermissionMode::Manual
        );
    }
}
#[test]
fn a_questionnaire_can_be_skipped() {
    let request = ask(AskKind::Questions(vec![question(true)]));
    let skipped = |message: &str| {
        valid_answer(
            &request,
            &command(
                &request,
                AskAnswer::Deny {
                    message: message.into(),
                },
            ),
        )
    };
    assert!(skipped(super::DECLINED_MESSAGE));
    assert!(!skipped(" "));
    let rt = runtime::<false>();
    assert!(rt.find("chat-ask-5-Skip").is_some());
}
#[test]
fn questionnaire_reviews_choices_and_preserves_them_when_going_back() {
    let request = ask(AskKind::Questions(vec![question(true)]));
    let mut rt = runtime::<false>();
    assert!(rt.find("chat-ask-5-Review answers").is_none());
    press(&mut rt, "chat-option-5-0-0");
    press(&mut rt, "chat-option-5-0-1");
    press(&mut rt, "chat-ask-5-Review answers");
    assert!(rt.find("chat-ask-5-Send answers").is_some());
    press(&mut rt, "chat-ask-5-Back");
    let response = &rt.state.home.chat.response;
    assert_eq!(
        response.field(&request, 0).map(|field| field.labels(true)),
        Some(vec!["JSON".into(), "Text".into()])
    );
    let mut next = request;
    next.ask = ChatAskId(6);
    assert!(response.field(&next, 0).is_none());
}
#[test]
fn answers_must_match_chat_request_question_and_cardinality() {
    let q = question(false);
    let request = ask(AskKind::Questions(vec![q.clone()]));
    let mut next = request.clone();
    next.chat.terminal = TerminalId(8);
    let answers = |title: &str, labels: &[&str]| {
        command(
            &request,
            AskAnswer::Answers(vec![PickedAnswer {
                question: title.into(),
                labels: labels.iter().map(|s| (*s).into()).collect(),
            }]),
        )
    };
    let valid = answers(&q.text, &["Custom format"]);
    assert!(valid_answer(&request, &valid));
    assert!(!valid_answer(&next, &valid));
    assert!(!valid_answer(&request, &answers("Wrong", &["Text"])));
    assert!(!valid_answer(
        &request,
        &answers(&q.text, &["JSON", "Text"])
    ));
    assert!(!valid_answer(&request, &answers(&q.text, &["  "])));
    assert!(!valid_answer(
        &request,
        &command(&request, AskAnswer::AllowAlways)
    ));
}

#[test]
fn an_empty_custom_input_preserves_a_selection_until_user_types() {
    let mut field = Field {
        choices: vec!["Text".into()],
        own: Some(TextEdit::new("")),
    };
    assert_eq!(field.labels(false), ["Text"]);
    field.own = Some(TextEdit::new("Custom"));
    assert_eq!(field.labels(false), ["Custom"]);
    assert_eq!(field.labels(true), ["Text", "Custom"]);
}
