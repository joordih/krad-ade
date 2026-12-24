use agent_client_protocol_schema::v1::MessageId;
use krad_domain::ToolOutput;

use crate::harness::acp::chat::output::SHOWN_OUTPUT_BYTES;

const ENTRY_SEPARATOR: &str = "\n";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum LogKey {
    Agent(Option<String>),
    Message(MessageId),
}

#[derive(Debug)]
struct LogEntry {
    key: Option<LogKey>,
    text: String,
}

#[derive(Debug, Default)]
pub(super) struct ChildLog {
    entries: Vec<LogEntry>,
    bytes: usize,
    truncated: bool,
}

impl ChildLog {
    fn push_entry(&mut self, key: Option<LogKey>, text: String) {
        self.bytes += text.len();
        self.entries.push(LogEntry { key, text });
        self.trim();
    }

    fn last_key(&self) -> Option<&LogKey> {
        self.entries.last().and_then(|entry| entry.key.as_ref())
    }

    pub(super) fn line(&mut self, text: &str) {
        self.push_entry(None, text.to_owned());
    }

    pub(super) fn agent(&mut self, message_id: Option<&str>, text: &str, boundary: bool) {
        let continues = !boundary && matches!(self.last_key(), Some(LogKey::Agent(_)));
        if continues {
            if let Some(entry) = self.entries.last_mut() {
                entry.text.push_str(text);
                self.bytes += text.len();
                self.trim();
            }
            return;
        }
        self.push_entry(
            Some(LogKey::Agent(message_id.map(str::to_owned))),
            text.to_owned(),
        );
    }

    pub(super) fn append_message(&mut self, id: &MessageId, text: &str) {
        let found = self
            .entries
            .iter_mut()
            .find(|entry| matches!(&entry.key, Some(LogKey::Message(kept)) if kept == id));
        if let Some(entry) = found {
            entry.text.push_str(text);
            self.bytes += text.len();
            self.trim();
            return;
        }
        self.push_entry(Some(LogKey::Message(id.clone())), text.to_owned());
    }

    pub(super) fn set_message(&mut self, id: &MessageId, text: String) {
        let Some(index) = self
            .entries
            .iter()
            .position(|entry| matches!(&entry.key, Some(LogKey::Message(kept)) if kept == id))
        else {
            if !text.is_empty() {
                self.push_entry(Some(LogKey::Message(id.clone())), text);
            }
            return;
        };
        if text.is_empty() {
            let removed = self.entries.remove(index);
            self.bytes = self.bytes.saturating_sub(removed.text.len());
            return;
        }
        let old = self.entries[index].text.len();
        self.bytes = self.bytes.saturating_sub(old) + text.len();
        self.entries[index].text = text;
        self.trim();
    }

    fn rendered_len(&self) -> usize {
        self.bytes + self.entries.len().saturating_sub(1)
    }

    fn trim(&mut self) {
        if self.rendered_len() <= SHOWN_OUTPUT_BYTES {
            return;
        }
        self.truncated = true;
        while self.rendered_len() > SHOWN_OUTPUT_BYTES {
            let excess = self.rendered_len() - SHOWN_OUTPUT_BYTES;
            let Some(first) = self.entries.first_mut() else {
                self.bytes = 0;
                return;
            };
            if first.text.len() <= excess {
                let removed = self.entries.remove(0);
                self.bytes = self.bytes.saturating_sub(removed.text.len());
                continue;
            }
            let mut start = excess;
            while !first.text.is_char_boundary(start) {
                start += 1;
            }
            first.text.drain(..start);
            self.bytes = self.bytes.saturating_sub(start);
        }
    }

    pub(super) fn output(&self) -> ToolOutput {
        let text = self
            .entries
            .iter()
            .map(|entry| entry.text.as_str())
            .collect::<Vec<_>>()
            .join(ENTRY_SEPARATOR);
        ToolOutput {
            text,
            truncated: self.truncated,
            exit_code: None,
            signal: None,
        }
    }
}
