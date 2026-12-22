use super::{setup, Request, Update};
use crate::{
    runtime::bridge::question::observe,
    shell::commands,
    test_support::press,
    test_support::{focused, key},
    State, WINDOW,
};
use krad_domain::{
    EnvironmentName, PromptAsker, PromptEnding, PromptForm, PromptItem, PromptReply, PromptSpec,
    PromptText, TerminalId, WhenNobody,
};
use krad_protocol::{
    Event, EventKind, Feed, PendingPrompt, PromptCommand, PromptEnded, PromptId, Seq,
};
use rune::{Env, Key, Runtime};
use std::sync::mpsc::{Receiver, Sender};

const TITLE: &str = "Move Login to forge?";
const OVERLAY: &str = "question-overlay";
const CANCEL: &str = "question-cancel";
const SUBMIT: &str = "question-submit";

struct App {
    rt: Runtime<State>,
    requests: Receiver<Request>,
    updates: Sender<Update>,
}

impl App {
    fn new() -> Self {
        let (bridge, requests, updates) = setup();
        let mut state = State::default();
        state.home.bridge = bridge;
        let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
        rt.set_strict_keys(true);
        rt.set_system_reduced_motion(true);
        rt.frame(0.);
        Self {
            rt,
            requests,
            updates,
        }
    }

    fn event(&mut self, kind: EventKind) {
        observe(&Feed::Event(Event { seq: Seq(1), kind }), &|update| {
            assert!(self.updates.send(update).is_ok());
        });
        self.rt.update(|s, tx| {
            s.home.bridge.poll(&mut s.home.chat, None, false);
            commands::poll(s, tx);
        });
        self.rt.frame(0.01);
    }

    fn ask(&mut self, id: u64, form: PromptForm) {
        self.event(EventKind::PromptRaised(Box::new(PendingPrompt {
            prompt: PromptId(id),
            spec: PromptSpec {
                title: TITLE.into(),
                detail: Some("It goes on there.".into()),
                form,
                timeout_secs: 60,
                when_nobody: WhenNobody::Wait,
                asker: PromptAsker::Agent {
                    environment: EnvironmentName::new("office".into()),
                    terminal: TerminalId(4),
                },
            },
        })));
    }

    fn end(&mut self, id: u64) {
        self.event(EventKind::PromptEnded(PromptEnded {
            prompt: PromptId(id),
            ending: PromptEnding::Answered,
        }));
    }

    fn sent(&self) -> Vec<PromptCommand> {
        self.requests
            .try_iter()
            .filter_map(|request| match request {
                Request::Question(command) => Some(command),
                _ => None,
            })
            .collect()
    }
}

fn items() -> Vec<PromptItem> {
    vec![
        PromptItem::new("move", "Move it"),
        PromptItem::new("stay", "Stay here"),
    ]
}

fn answer(id: u64, reply: PromptReply) -> PromptCommand {
    PromptCommand::Answer {
        prompt: PromptId(id),
        reply,
    }
}

#[test]
fn a_choice_waits_for_a_deliberate_press_and_answers_once() {
    let mut app = App::new();
    app.ask(
        3,
        PromptForm::Choice {
            items: items(),
            allow_other: false,
        },
    );
    assert!(app.rt.find(OVERLAY).is_some());
    assert_eq!(focused(&app.rt).as_deref(), Some(CANCEL));
    assert!(app.rt.find(SUBMIT).is_none());
    press(&mut app.rt, "question-option-0");
    assert!(app.rt.find("question-option-0").is_none());
    let chosen = PromptReply::Chosen { id: "move".into() };
    assert_eq!(app.sent(), [answer(3, chosen)]);
    app.end(3);
    assert!(app.rt.find(OVERLAY).is_none());
}

#[test]
fn several_options_and_typed_answers_are_sent_and_escape_cancels() {
    let mut app = App::new();
    app.ask(4, PromptForm::Multi { items: items() });
    press(&mut app.rt, "question-option-1");
    press(&mut app.rt, "question-option-0");
    press(&mut app.rt, "question-option-0");
    press(&mut app.rt, SUBMIT);
    let picked = PromptReply::Picked {
        ids: vec!["stay".into()],
    };
    assert_eq!(app.sent(), [answer(4, picked)]);
    let text = || PromptForm::Text {
        placeholder: None,
        value: None,
        secret: false,
    };
    app.ask(5, text());
    app.end(4);
    key(&mut app.rt, Key::Enter);
    assert_eq!(app.sent(), []);
    key(&mut app.rt, Key::Text("Blue".into()));
    key(&mut app.rt, Key::Enter);
    let typed = PromptReply::Text {
        text: PromptText::new("Blue".into()),
    };
    assert_eq!(app.sent(), [answer(5, typed)]);
    app.ask(6, text());
    app.end(5);
    key(&mut app.rt, Key::Escape);
    let cancelled = PromptCommand::Cancel {
        prompt: PromptId(6),
    };
    assert_eq!(app.sent(), [cancelled]);
}

#[test]
fn a_secret_question_is_never_shown_in_a_plain_field() {
    let mut app = App::new();
    app.ask(
        7,
        PromptForm::Text {
            placeholder: None,
            value: None,
            secret: true,
        },
    );
    assert!(app.rt.find(OVERLAY).is_none());
}
