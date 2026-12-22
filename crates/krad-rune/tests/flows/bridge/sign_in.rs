use super::{setup, Request, Update};
use crate::{
    runtime::bridge::sign_in::observe,
    shell::commands,
    test_support::press,
    test_support::{focused, key},
    State, WINDOW,
};
use krad_domain::{CloudRunnerId, PromptAsker, PromptKind};
use krad_protocol::{Event, EventKind, Feed, HostPrompt, PromptId, Seq};
use rune::{Env, Key, Runtime};
use std::sync::mpsc::{Receiver, Sender};

const INPUT: &str = "host-prompt-secret";
const SUBMIT: &str = "host-prompt-submit";
const CANCEL: &str = "host-prompt-cancel";
const SAMPLE: &str = "local test phrase";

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
        self.poll();
    }
    fn poll(&mut self) {
        self.rt.update(|s, tx| {
            s.home.bridge.poll(&mut s.home.chat, None, false);
            commands::poll(s, tx);
        });
        self.rt.frame(0.01);
    }
    fn ask(&mut self, id: u64, kind: PromptKind) {
        self.event(EventKind::HostPrompted(HostPrompt {
            prompt: PromptId(id),
            asker: PromptAsker::Runner {
                runner: CloudRunnerId(1),
            },
            kind,
            text: "SSH test".into(),
        }));
    }
    fn settle(&mut self, id: u64) {
        self.event(EventKind::HostPromptSettled {
            prompt: PromptId(id),
        });
    }
    fn answers(&self) -> Vec<(PromptId, Option<rune::SecretString>)> {
        self.requests
            .try_iter()
            .filter_map(|r| match r {
                Request::SignIn(id, answer) => Some((id, answer)),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn secret_goes_once_to_the_original_prompt_and_never_to_accessibility() {
    let mut app = App::new();
    app.ask(7, PromptKind::Secret);
    assert_eq!(focused(&app.rt).as_deref(), Some(INPUT));
    key(&mut app.rt, Key::Enter);
    assert_eq!(app.answers().len(), 0);
    key(&mut app.rt, Key::Text(SAMPLE.into()));
    assert!(!app.rt.a11y_json().contains(SAMPLE));
    app.ask(8, PromptKind::Confirm);
    assert!(app.rt.find(INPUT).is_some());
    key(&mut app.rt, Key::Enter);
    key(&mut app.rt, Key::Enter);
    let answers = app.answers();
    assert!(
        matches!(answers.as_slice(),[(PromptId(7),Some(answer))] if answer.expose_secret(|value|value==SAMPLE))
    );
    assert!(app.rt.find(INPUT).is_none());
    app.settle(7);
    assert_eq!(focused(&app.rt).as_deref(), Some(CANCEL));
    assert!(app.rt.find(INPUT).is_none());
    press(&mut app.rt, SUBMIT);
    assert!(
        matches!(app.answers().as_slice(),[(PromptId(8),Some(answer))] if answer.expose_secret(|value|value=="yes"))
    );
    app.settle(8);
    assert!(app.rt.find("host-prompt-overlay").is_none());
}

#[test]
fn expiry_drops_typed_input_and_escape_cancels_the_next_request() {
    let mut app = App::new();
    app.ask(10, PromptKind::Secret);
    key(&mut app.rt, Key::Text(SAMPLE.into()));
    app.ask(11, PromptKind::Secret);
    app.settle(10);
    key(&mut app.rt, Key::Enter);
    assert_eq!(app.answers().len(), 0);
    key(&mut app.rt, Key::Escape);
    assert!(matches!(app.answers().as_slice(), [(PromptId(11), None)]));
}

#[test]
fn disconnect_and_non_app_questions_never_offer_a_secret_field() {
    let mut app = App::new();
    app.event(EventKind::HostPrompted(HostPrompt {
        prompt: PromptId(10),
        asker: PromptAsker::Extension {
            extension: "example".into(),
        },
        kind: PromptKind::Secret,
        text: "Test".into(),
    }));
    assert!(app.rt.find(INPUT).is_none());
    app.ask(11, PromptKind::Secret);
    key(&mut app.rt, Key::Text(SAMPLE.into()));
    assert!(app
        .updates
        .send(Update::ReadOnly("Disconnected".into()))
        .is_ok());
    app.poll();
    assert!(app.rt.find(INPUT).is_none());
    assert_eq!(app.answers().len(), 0);
}
