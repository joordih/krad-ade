use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::bookmark::TurnPrint;
use crate::mention::Mention;

use super::{ChatMessage, Speaker};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ChatTurn {
    pub turn: TurnPrint,
    pub repeat: u32,
}

fn question_turn(question: &ChatMessage) -> Option<TurnPrint> {
    let text = question.text.trim();
    let images = question
        .mentions
        .iter()
        .filter_map(|mention| match mention {
            Mention::Image(image) => Some(image.path.as_os_str().as_encoded_bytes()),
            Mention::Path(_) => None,
        });
    let mut turn = TurnPrint::from(text);
    let mut shown = !text.is_empty();
    for image in images {
        turn = turn.and(image);
        shown = true;
    }
    shown.then_some(turn)
}

#[must_use]
pub fn chat_turns(messages: &[ChatMessage]) -> Vec<Option<ChatTurn>> {
    let mut asked: HashMap<TurnPrint, u32> = HashMap::new();
    let mut turn: Option<ChatTurn> = None;
    messages
        .iter()
        .map(|message| {
            if message.speaker == Speaker::User {
                turn = question_turn(message).map(|print| {
                    let seen = asked.entry(print).or_default();
                    let repeat = *seen;
                    *seen += 1;
                    ChatTurn {
                        turn: print,
                        repeat,
                    }
                });
            }
            turn
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mention::{ChatImage, ImageFormat};
    use std::path::PathBuf;

    fn message(speaker: Speaker, text: &str) -> ChatMessage {
        ChatMessage::new(speaker, text.to_owned())
    }

    fn picture(path: &str) -> ChatMessage {
        let mut question = message(Speaker::User, "");
        question.mentions.push(Mention::Image(ChatImage {
            path: PathBuf::from(path),
            format: ImageFormat::Png,
        }));
        question
    }

    #[test]
    fn every_message_after_a_question_belongs_to_that_turn() {
        let turns = chat_turns(&[
            message(Speaker::User, "Fix the build"),
            message(Speaker::Assistant, ""),
        ]);
        assert_eq!(
            turns,
            vec![
                Some(ChatTurn {
                    turn: TurnPrint::from("Fix the build"),
                    repeat: 0,
                }),
                Some(ChatTurn {
                    turn: TurnPrint::from("Fix the build"),
                    repeat: 0,
                }),
            ]
        );
    }

    #[test]
    fn the_same_question_asked_twice_counts_a_second_repeat() {
        let turns = chat_turns(&[
            message(Speaker::User, "Run the tests"),
            message(Speaker::Assistant, ""),
            message(Speaker::User, "Run the tests"),
            message(Speaker::Assistant, ""),
        ]);
        assert_eq!(turns[0].map(|turn| turn.repeat), Some(0));
        assert_eq!(turns[2].map(|turn| turn.repeat), Some(1));
        assert_eq!(turns[1], turns[0]);
        assert_eq!(turns[3], turns[2]);
    }

    #[test]
    fn a_message_before_any_question_has_no_turn() {
        let turns = chat_turns(&[message(Speaker::Assistant, "")]);
        assert_eq!(turns, vec![None]);
    }

    #[test]
    fn a_question_with_only_an_image_counts_by_its_image() {
        let turns = chat_turns(&[picture("/shots/a.png"), picture("/shots/b.png")]);
        assert_ne!(turns[0], turns[1]);
        assert_eq!(turns[1].map(|turn| turn.repeat), Some(0));
        assert!(turns[0].is_some());
    }
}
