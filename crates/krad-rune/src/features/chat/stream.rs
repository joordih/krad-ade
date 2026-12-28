use crate::runtime::chat::feed::SharedChat;
use krad_domain::{AnswerPart, ChatMessage, Speaker};
use rune::Tx;
use std::time::{Duration, Instant};

mod pace;
mod snap;

use pace::{Pace, STEP};

const SETTLE: Duration = Duration::from_millis(400);

#[derive(Default)]
pub(super) struct Stream {
    arrival: Option<Arrival>,
    has_news: bool,
}

struct Arrival {
    part: usize,
    floor: usize,
    pace: Pace,
    holds_rows: bool,
    landed: Option<Instant>,
}

impl Arrival {
    fn visible<'a>(&self, text: &'a str) -> &'a str {
        if self.has_landed() && !self.holds_rows {
            return text;
        }
        let shown = snap::visible(text, self.pace.shown(), self.holds_rows);
        &text[..text.floor_char_boundary(shown.max(self.floor))]
    }

    fn has_landed(&self) -> bool {
        self.pace.has_landed()
    }

    fn advance(&mut self, now: Instant) -> bool {
        let before = (self.pace.shown(), self.holds_rows);
        self.pace.tick(now);
        self.holds_rows = self.pace.holds_rows(now);
        if self.has_landed() && self.landed.is_none() {
            self.landed = Some(now);
        }
        before != (self.pace.shown(), self.holds_rows)
    }

    fn is_settled(&self, now: Instant) -> bool {
        self.landed
            .is_some_and(|at| now.saturating_duration_since(at) >= SETTLE)
    }
}

fn tail(message: &ChatMessage) -> Option<(usize, &str)> {
    if message.speaker != Speaker::Assistant {
        return None;
    }
    let parts = message.parts.len();
    match message.parts.last() {
        Some(AnswerPart::Text(text)) => Some((parts - 1, text)),
        None => Some((parts, &message.text)),
        _ => None,
    }
}

impl Stream {
    pub(super) const fn is_active(&self) -> bool {
        self.arrival.is_some()
    }

    pub(super) fn is_writing(&self) -> bool {
        self.arrival.as_ref().is_some_and(|a| !a.has_landed())
    }

    pub(super) fn prefix<'a>(&self, part: usize, text: &'a str) -> &'a str {
        match &self.arrival {
            Some(a) if a.part == part => a.visible(text),
            _ => text,
        }
    }

    fn next(&self, before: &SharedChat, after: &SharedChat, now: Instant) -> Option<Arrival> {
        let old = &before.tail;
        let new = &after.tail;
        if old.chat != new.chat
            || old.from != new.from
            || new.len < old.len
            || !(before.state.working || after.state.working)
        {
            return None;
        }
        let (part, text) = tail(new.messages.last()?)?;
        let mut prior = "";
        if old.len == new.len {
            let previous = old.messages.last()?;
            if previous.speaker != Speaker::Assistant {
                return None;
            }
            prior = tail(previous)
                .filter(|(i, _)| *i == part)
                .map_or("", |(_, prior)| prior);
        }
        if !text.starts_with(prior) || text.len() == prior.len() {
            return None;
        }
        let running = self
            .arrival
            .as_ref()
            .filter(|a| a.part == part && !prior.is_empty() && a.pace.len() == prior.len());
        let (floor, mut pace) = running.map_or_else(
            || (prior.len(), Pace::new(prior.len(), text.len(), now)),
            |a| {
                let mut pace = a.pace.clone();
                pace.arrive(text.len(), now);
                (a.visible(prior).len(), pace)
            },
        );
        if !after.state.working {
            pace.finish(now);
        }
        Some(Arrival {
            part,
            floor,
            holds_rows: pace.holds_rows(now),
            pace,
            landed: None,
        })
    }

    fn finish(&mut self, now: Instant) {
        if let Some(a) = &mut self.arrival {
            a.pace.finish(now);
        }
    }

    fn advance(&mut self, now: Instant) -> bool {
        let Some(a) = &mut self.arrival else {
            return false;
        };
        if a.is_settled(now) {
            self.arrival = None;
            return true;
        }
        a.advance(now)
    }
}

impl super::Model {
    pub(crate) fn receive_text(&mut self, before: Option<&SharedChat>, after: &SharedChat) {
        let Some(before) = before else {
            self.stream = Stream::default();
            return;
        };
        if before.tail.chat == after.tail.chat {
            self.stream.has_news = true;
        }
        if before.tail.chat == after.tail.chat
            && before.tail.from == after.tail.from
            && before.tail.len == after.tail.len
            && before.tail.messages.last().and_then(tail)
                == after.tail.messages.last().and_then(tail)
        {
            if !after.state.working {
                self.stream.finish(Instant::now());
            }
            return;
        }
        self.stream.arrival = self.stream.next(before, after, Instant::now());
    }

    pub(crate) fn advance_text(&mut self, tx: &mut Tx) -> bool {
        let changed = self.stream.advance(Instant::now());
        if std::mem::take(&mut self.stream.has_news) && self.reading.position.is_none() {
            tx.grow_visible_tail_with_ink(self.seat.key(super::conversation::ROWS));
        }
        if self.stream.is_active() {
            tx.wake_after(STEP);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::chat::feed::SharedPage;
    use krad_domain::{AgentPreset, EnvironmentName, TerminalId};
    use krad_protocol::{AgentRef, ChatState};

    fn summary(text: &str, working: bool) -> SharedChat {
        let mut state = ChatState::new(AgentPreset::Codex);
        state.working = working;
        SharedChat {
            state,
            asks: Vec::new(),
            tail: SharedPage {
                chat: AgentRef {
                    environment: EnvironmentName::new("workspace".into()),
                    terminal: TerminalId(1),
                },
                len: 1,
                from: 0,
                messages: [ChatMessage::new(Speaker::Assistant, text.into())]
                    .into_iter()
                    .collect(),
            },
        }
    }

    fn drain(stream: &mut Stream, start: Instant, text: &str) -> Duration {
        let mut elapsed = Duration::ZERO;
        while stream.prefix(0, text).len() < text.len() {
            elapsed += STEP;
            stream.advance(start + elapsed);
        }
        elapsed
    }

    #[test]
    fn continuous_updates_show_progress_before_the_last_chunk() {
        for interval in [1, 8, 16] {
            let mut stream = Stream::default();
            let start = Instant::now();
            let mut old = summary("", true);
            let mut shown = 0;
            for step in 1..=120 {
                let elapsed = Duration::from_millis(interval * step);
                let text = "word ".repeat(usize::try_from(step).unwrap_or_default());
                let new = summary(&text, step < 120);
                stream.arrival = stream.next(&old, &new, start + elapsed);
                stream.advance(start + elapsed);
                let prefix = stream.prefix(0, &text);
                assert!(prefix.len() >= shown);
                shown = prefix.len();
                old = new;
            }
            assert!(shown > 0, "{interval} ms between chunks");
            let text = "word ".repeat(120);
            drain(
                &mut stream,
                start + Duration::from_millis(interval * 120),
                &text,
            );
            assert_eq!(stream.prefix(0, &text), text);
        }
    }

    #[test]
    fn a_block_that_arrives_whole_is_written_out_while_the_turn_goes_on() {
        let mut stream = Stream::default();
        let start = Instant::now();
        let text = "a block that arrived whole ".repeat(140);
        stream.arrival = stream.next(&summary("", true), &summary(&text, true), start);
        stream.advance(start + STEP);
        assert!(stream.prefix(0, &text).len() < text.len() / 10);
        let took = drain(&mut stream, start + STEP, &text);
        assert!(
            took > Duration::from_millis(150) && took < Duration::from_secs(1),
            "{took:?}"
        );
        assert!(stream.is_active() && !stream.is_writing());
        stream.advance(start + STEP + took + SETTLE);
        assert!(!stream.is_active());
    }

    #[test]
    fn the_end_of_the_turn_hurries_what_is_left() {
        let mut model = crate::features::chat::Model::default();
        let text = "still to be written ".repeat(200);
        let live = summary(&text, true);
        model.receive_text(Some(&summary("", true)), &live);
        model.receive_text(Some(&live), &summary(&text, false));
        let now = Instant::now();
        model.stream.advance(now + STEP * 2);
        assert!(model.stream.is_writing());
        model.stream.advance(now + STEP * 7);
        assert_eq!(model.stream.prefix(0, &text), text);
    }

    #[test]
    fn a_word_that_grows_never_disappears() {
        let mut stream = Stream::default();
        let now = Instant::now();
        stream.arrival = stream.next(
            &summary("See Hel", true),
            &summary("See Hello you", true),
            now,
        );
        assert_eq!(stream.prefix(0, "See Hello you"), "See Hel");
    }

    #[test]
    fn a_late_chunk_only_animates_what_it_adds() {
        let mut stream = Stream::default();
        let start = Instant::now();
        let first = summary("Hola 🌍", true);
        let last = summary("Hola 🌍 ¡hecho!", false);
        stream.arrival = stream.next(&summary("", true), &first, start);
        let landed = start + drain(&mut stream, start, "Hola 🌍");
        stream.arrival = stream.next(&first, &last, landed);
        assert_eq!(stream.prefix(0, "Hola 🌍 ¡hecho!"), "Hola 🌍");
        drain(&mut stream, landed, "Hola 🌍 ¡hecho!");
    }

    #[test]
    fn only_the_live_tail_is_revealed_in_stages() {
        use crate::{
            features::chat::{timeline, Earlier, Messages},
            State,
        };
        use rune::{Env, Runtime};
        use std::sync::Arc;
        const ANSWER: &str = "first half of it and then the second half";
        fn verify<const LIVE: bool, const REDUCED: bool>() {
            let start = Instant::now();
            let mut initial = State::default();
            let stream = &mut initial.home.chat.stream;
            stream.arrival = stream.next(&summary("", true), &summary(ANSWER, false), start);
            stream.advance(start + STEP * 3);
            let mut rt = Runtime::new(
                initial,
                move |s, _| {
                    let messages = if LIVE {
                        Messages::Live(Arc::new(summary(ANSWER, false)))
                    } else {
                        Messages::Saved(
                            Arc::from([Arc::new(ChatMessage::new(
                                Speaker::Assistant,
                                ANSWER.into(),
                            ))]),
                            0,
                        )
                    };
                    timeline(&s.home.chat, messages, false, Earlier::None, REDUCED)
                },
                (700., 600.),
                Env::new(true, 1.),
            );
            rt.set_strict_keys(true);
            rt.frame(0.);
            let labels = rt.a11y_json();
            assert!(labels.contains("first half"));
            assert_eq!(labels.contains("the second half"), !LIVE || REDUCED);
            rt.update(|s, _| {
                s.home.chat.stream.advance(start + SETTLE);
            });
            rt.frame(0.);
            assert!(rt.a11y_json().contains(ANSWER));
        }
        verify::<true, false>();
        verify::<true, true>();
        verify::<false, false>();
    }

    #[test]
    fn a_growing_answer_climbs_instead_of_jumping() {
        use crate::{
            features::chat::{timeline, Earlier, Messages},
            State,
        };
        use rune::{Env, Runtime};
        use std::sync::Arc;
        const FRAME: f64 = 1. / 60.;
        const FRAMES: usize = 240;
        const LARGEST_STEP: f32 = 18.;
        let mut rt = Runtime::new(
            State::default(),
            |s, _| {
                let text =
                    "a line of the answer that keeps growing ".repeat(1 + s.home.chat.visible);
                let mut chat = summary(&text, true);
                let mut message = ChatMessage::new(Speaker::Assistant, text);
                message.running = true;
                chat.tail.messages = [message].into_iter().collect();
                let messages = Messages::Live(Arc::new(chat));
                timeline(&s.home.chat, messages, true, Earlier::None, false)
            },
            (700., 900.),
            Env::new(true, 1.),
        );
        rt.set_strict_keys(true);
        rt.update(|s, _| s.home.chat.visible = 1);
        rt.frame(0.);
        rt.settle_all();
        rt.frame(0.);
        let bottom = |rt: &Runtime<State>| {
            rt.presented("chat-working")
                .map_or(0., |([_, top, _, _], _)| top)
        };
        let mut before = bottom(&rt);
        let first = before;
        rt.update(|s, _| s.home.chat.visible = 60);
        for _ in 0..FRAMES {
            rt.frame(FRAME);
            let now = bottom(&rt);
            assert!(
                now >= before - 0.5 && now - before < LARGEST_STEP,
                "{before} {now}"
            );
            before = now;
        }
        assert!(before > first * 4., "{first} {before}");
    }

    #[test]
    fn snapshots_prepends_and_replacements_are_immediate() {
        let mut model = crate::features::chat::Model::default();
        let mut initial = summary("First", true);
        model.receive_text(None, &initial);
        assert!(model.stream.arrival.is_none());
        let next = summary("First reply", true);
        model.receive_text(Some(&initial), &next);
        assert!(model.stream.arrival.is_some());
        model.receive_text(Some(&next), &summary("Different", true));
        assert!(model.stream.arrival.is_none());
        initial.tail.from = 1;
        initial.tail.len = 2;
        let mut history = next;
        history.tail.len = 2;
        history.tail.messages = [
            ChatMessage::new(Speaker::User, "prompt".into()),
            history.tail.messages[0].clone(),
        ]
        .into_iter()
        .collect();
        model.receive_text(Some(&initial), &history);
        assert!(model.stream.arrival.is_none());
    }
}
