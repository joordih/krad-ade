use crate::runtime::chat::feed::SharedChat;
use krad_domain::{estimate_tokens, AnswerPart, ChatMessage, Speaker};
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct Parts {
    pub(in crate::features::session::context) context: krad_protocol::ChatContext,
    pub(in crate::features::session::context) first_message: usize,
    pub(in crate::features::session::context) total_messages: usize,
    pub(in crate::features::session::context) counts: [u64; 3],
    pub(super) list: Vec<Part>,
}
enum Source {
    Text,
    Summary(usize),
    Output(usize),
}
pub(super) struct Part {
    pub(super) kind: usize,
    pub(super) title: String,
    pub(super) path: String,
    pub(super) count: u64,
    message: Arc<ChatMessage>,
    source: Source,
    pub(super) blocks: Vec<std::ops::Range<usize>>,
}
impl Part {
    pub(super) fn text(&self) -> &str {
        let msg = &self.message;
        let index = match self.source {
            Source::Text => return &msg.text,
            Source::Summary(i) | Source::Output(i) => i,
        };
        let Some(AnswerPart::Tool(call)) = msg.parts.get(index) else {
            return "";
        };
        if matches!(self.source, Source::Summary(_)) {
            return &call.summary;
        }
        call.id
            .as_ref()
            .and_then(|id| msg.tool_outputs.get(id))
            .map_or("", |o| o.text.as_str())
    }
}
impl Parts {
    fn add(
        &mut self,
        message: &Arc<ChatMessage>,
        source: Source,
        kind: usize,
        title: String,
        path: String,
    ) {
        let mut part = Part {
            message: message.clone(),
            source,
            kind,
            title,
            path,
            count: 0,
            blocks: vec![],
        };
        if part.text().is_empty() {
            return;
        }
        part.blocks = blocks(part.text());
        part.count = u64::try_from(estimate_tokens(part.text())).unwrap_or_default();
        self.counts[kind] += part.count;
        self.list.push(part);
    }
    pub(super) fn index(&mut self, index: usize, msg: &Arc<ChatMessage>) {
        let kind = match msg.speaker {
            Speaker::User => 0,
            Speaker::Assistant => 1,
        };
        self.add(
            msg,
            Source::Text,
            kind,
            msg.text.chars().take(64).collect(),
            format!("messages[{index}]"),
        );
        for (j, p) in msg.parts.iter().enumerate() {
            let AnswerPart::Tool(call) = p else { continue };
            let path = format!("messages[{index}].parts[{j}]");
            self.add(
                msg,
                Source::Summary(j),
                2,
                call.name.clone(),
                format!("{path}.summary"),
            );
            self.add(
                msg,
                Source::Output(j),
                2,
                format!("{} · Result", call.name),
                format!("{path}.output"),
            );
        }
    }
    pub(in crate::features::session::context) fn from_chat(chat: &SharedChat) -> Self {
        let page = &chat.tail;
        let mut result = Self {
            context: chat.state.context.clone(),
            first_message: page.from,
            total_messages: page.len,
            ..Self::default()
        };
        for i in 0..page.messages.len() {
            if let Some(msg) = page.messages.get(i) {
                result.index(page.from + i, msg);
            }
        }
        result
    }
}

// Build offsets off the UI thread. Keep short text selectable as a single unit.
fn blocks(text: &str) -> Vec<std::ops::Range<usize>> {
    const MAX: usize = 1536;
    if text.len() <= MAX && text.lines().take(33).count() <= 32 {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let mut end = (start + MAX).min(text.len());
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        if let Some((last, _)) = text[start..end].match_indices('\n').take(12).last() {
            end = start + last + 1;
        }
        ranges.push(start..end);
        start = end;
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocks_preserve_text_and_bound_long_lines() {
        for text in [
            "a\n".repeat(20000),
            "🌱ñ".repeat(18000),
            "a\r\n\n".repeat(700),
        ] {
            let ranges = blocks(&text);
            assert!(ranges.len() > 1);
            assert!(ranges.iter().all(|r| !r.is_empty() && r.len() <= 1536));
            assert_eq!(
                ranges.into_iter().map(|r| &text[r]).collect::<String>(),
                text
            );
        }
    }
}
