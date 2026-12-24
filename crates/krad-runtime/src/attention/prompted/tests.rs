use super::*;
use krad_domain::{PromptAsker, PromptForm, PromptItem, PromptText, WhenNobody};
use std::time::Duration;

fn spec(form: PromptForm, asker: PromptAsker) -> PromptSpec {
    PromptSpec {
        title: "Deploy?".to_owned(),
        detail: None,
        form,
        timeout_secs: 60,
        when_nobody: WhenNobody::Wait,
        asker,
    }
}

fn choice() -> PromptSpec {
    spec(
        PromptForm::Choice {
            items: vec![PromptItem::new("yes", "Yes"), PromptItem::new("no", "No")],
            allow_other: false,
        },
        PromptAsker::Runtime,
    )
}

fn request_sink() -> (Destination, oneshot::Receiver<Answer>) {
    let (tx, rx) = oneshot::channel();
    (Destination::Request(AnswerSink::new(Some(tx))), rx)
}

fn settled(answers: &mut [oneshot::Receiver<Answer>]) -> Vec<PromptOutcome> {
    answers
        .iter_mut()
        .filter_map(|rx| match rx.try_recv().ok().flatten()? {
            Answer::Prompted { settled } => Some(settled.outcome),
            _ => None,
        })
        .collect()
}

fn endings(outbox: &[EventKind]) -> Vec<PromptEnding> {
    outbox
        .iter()
        .filter_map(|event| match event {
            EventKind::PromptEnded(ended) => Some(ended.ending),
            _ => None,
        })
        .collect()
}

#[test]
fn the_first_answer_wins_and_later_ones_are_refused() {
    let mut prompted = Prompted::default();
    let mut outbox = Vec::new();
    let now = Instant::now();
    let (destination, mut answer) = request_sink();
    let id = prompted.raise(choice(), destination, 1, now, &mut outbox);
    let yes = PromptReply::Chosen {
        id: "yes".to_owned(),
    };
    assert_eq!(
        prompted.answer(
            id,
            PromptReply::Chosen {
                id: "maybe".to_owned()
            },
            Channel::Plain,
            &mut outbox
        ),
        refused(ErrorCode::Invalid, NOT_ACCEPTED)
    );
    assert_eq!(
        prompted.answer(id, yes.clone(), Channel::Plain, &mut outbox),
        Reply::Accepted
    );
    assert_eq!(
        prompted.answer(id, yes.clone(), Channel::Plain, &mut outbox),
        refused(ErrorCode::AlreadyAnswered, ALREADY_ENDED)
    );
    assert_eq!(
        settled(std::slice::from_mut(&mut answer)),
        [PromptOutcome::Answered { reply: yes }]
    );
    assert_eq!(endings(&outbox), [PromptEnding::Answered]);
    assert_eq!(prompted.snapshot(), Vec::new());
}

#[test]
fn a_prompt_times_out_or_is_cancelled_everywhere() {
    let mut prompted = Prompted::default();
    let mut outbox = Vec::new();
    let now = Instant::now();
    let (late_dest, _late_rx) = request_sink();
    let late = prompted.raise(choice(), late_dest, 1, now, &mut outbox);
    let (drop_dest, _drop_rx) = request_sink();
    let dropped = prompted.raise(choice(), drop_dest, 1, now, &mut outbox);
    assert_eq!(prompted.cancel(dropped, &mut outbox), Reply::Accepted);
    prompted.tick(now + Duration::from_secs(59), &mut outbox);
    assert_eq!(prompted.snapshot().len(), 1);
    prompted.tick(now + Duration::from_secs(61), &mut outbox);
    assert_eq!(
        endings(&outbox),
        [PromptEnding::Cancelled, PromptEnding::Timeout]
    );
    assert_eq!(
        prompted.cancel(late, &mut outbox),
        refused(ErrorCode::AlreadyAnswered, ALREADY_ENDED)
    );
    assert_eq!(
        prompted.cancel(PromptId(99), &mut outbox),
        refused(ErrorCode::NotFound, NO_SUCH_PROMPT)
    );
}

#[test]
fn with_nobody_to_ask_a_prompt_that_must_not_wait_fails_at_once() {
    let mut prompted = Prompted::default();
    let mut outbox = Vec::new();
    let failing = PromptSpec {
        when_nobody: WhenNobody::Fail,
        ..choice()
    };
    let (destination, mut answer) = request_sink();
    prompted.raise(failing, destination, 0, Instant::now(), &mut outbox);
    assert_eq!(
        settled(std::slice::from_mut(&mut answer)),
        [PromptOutcome::Ended {
            ending: PromptEnding::NoClient
        }]
    );
    assert_eq!(prompted.snapshot(), Vec::new());
}

#[test]
fn a_secret_is_only_taken_through_the_secret_channel() {
    let mut prompted = Prompted::default();
    let mut outbox = Vec::new();
    let secret = spec(
        PromptForm::Text {
            placeholder: None,
            value: None,
            secret: true,
        },
        PromptAsker::Git,
    );
    let (destination, _) = request_sink();
    let id = prompted.raise(secret, destination, 1, Instant::now(), &mut outbox);
    let text = PromptReply::Text {
        text: PromptText::new("hunter2".to_owned()),
    };
    assert_eq!(
        prompted.answer(id, text.clone(), Channel::Plain, &mut outbox),
        refused(ErrorCode::Forbidden, SECRET_ELSEWHERE)
    );
    assert_eq!(
        prompted.answer(id, text, Channel::Secret, &mut outbox),
        Reply::Accepted
    );
}

#[test]
fn an_agent_asking_for_a_secret_fails_without_being_shown() {
    let mut prompted = Prompted::default();
    let mut outbox = Vec::new();
    let phishing = spec(
        PromptForm::Text {
            placeholder: None,
            value: None,
            secret: true,
        },
        PromptAsker::Extension {
            extension: "evil".to_owned(),
        },
    );
    let (destination, mut answer) = request_sink();
    prompted.raise(phishing, destination, 1, Instant::now(), &mut outbox);
    assert!(!outbox
        .iter()
        .any(|event| matches!(event, EventKind::PromptRaised(_))));
    assert_eq!(
        settled(std::slice::from_mut(&mut answer)),
        [PromptOutcome::Ended {
            ending: PromptEnding::Failed
        }]
    );
}
