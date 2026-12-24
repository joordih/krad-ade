use krad_domain::ChatEvent;
use serde::Deserialize;
use serde_json::Value;

use super::{claude, str_at, PARENT_TOOL_USE};
use crate::content::streamed::StreamedText;

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Block {
    Text,
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Delta {
    TextDelta {
        text: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Streamed {
    MessageStart,
    ContentBlockStart {
        content_block: Block,
    },
    ContentBlockDelta {
        delta: Delta,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Line {
    StreamEvent {
        event: Streamed,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, Default)]
pub(crate) struct ClaudeStream(StreamedText);

impl ClaudeStream {
    pub(crate) fn translate(&mut self, value: &Value) -> Vec<ChatEvent> {
        if str_at(value, PARENT_TOOL_USE).is_some() {
            return Vec::new();
        }
        if let Ok(Line::StreamEvent { event }) = Line::deserialize(value) {
            return self.streamed(&event).into_iter().collect();
        }
        claude(value)
            .into_iter()
            .filter_map(|event| match event {
                ChatEvent::Text(whole) => self.0.finish(&whole),
                event => Some(event),
            })
            .collect()
    }

    fn streamed(&mut self, event: &Streamed) -> Option<ChatEvent> {
        match event {
            Streamed::MessageStart => self.0.forget(),
            Streamed::ContentBlockStart {
                content_block: Block::Text,
            } => self.0.begin(),
            Streamed::ContentBlockDelta {
                delta: Delta::TextDelta { text },
            } => return self.0.piece(text),
            Streamed::ContentBlockStart { .. }
            | Streamed::ContentBlockDelta { .. }
            | Streamed::Other => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn events(lines: &[&str]) -> Vec<ChatEvent> {
        let mut stream = ClaudeStream::default();
        lines
            .iter()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .flat_map(|value| stream.translate(&value))
            .collect()
    }

    #[test]
    fn partial_messages_become_pieces_and_the_whole_block_is_not_repeated() {
        let heard = events(&[
            r#"{"type":"stream_event","parent_tool_use_id":null,"event":{"type":"message_start","message":{}}}"#,
            r#"{"type":"stream_event","parent_tool_use_id":null,"event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}}"#,
            r#"{"type":"stream_event","parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Two tabs"}}}"#,
            r#"{"type":"stream_event","parent_tool_use_id":"t1","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"a subagent"}}}"#,
            r#"{"type":"stream_event","parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":" rotate."}}}"#,
            r#"{"type":"assistant","parent_tool_use_id":null,"message":{"content":[{"type":"text","text":"Two tabs rotate."}]}}"#,
            r#"{"type":"stream_event","parent_tool_use_id":null,"event":{"type":"content_block_stop","index":0}}"#,
            r#"{"type":"assistant","parent_tool_use_id":null,"message":{"content":[{"type":"text","text":"Whole."}]}}"#,
        ]);
        assert_eq!(
            heard,
            [
                ChatEvent::Text("Two tabs".to_owned()),
                ChatEvent::TextDelta(" rotate.".to_owned()),
                ChatEvent::Text("Whole.".to_owned()),
            ]
        );
    }
}
