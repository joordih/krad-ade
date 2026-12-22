use krad_domain::ToolOutput;

use crate::acp::terminals::TerminalOutputResponse;

pub(crate) const SHOWN_OUTPUT_BYTES: usize = 64 * 1024;

#[derive(Debug, Default)]
pub(crate) struct BoundedText {
    text: String,
    truncated: bool,
}

impl BoundedText {
    pub(crate) fn push(&mut self, piece: &str) {
        self.text.push_str(piece);
        let over = self.text.len().saturating_sub(SHOWN_OUTPUT_BYTES);
        if over == 0 {
            return;
        }
        let mut start = over;
        while !self.text.is_char_boundary(start) {
            start += 1;
        }
        self.text.drain(..start);
        self.truncated = true;
    }

    pub(crate) fn clear(&mut self) {
        self.text.clear();
        self.truncated = false;
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.text
    }

    pub(crate) fn is_truncated(&self) -> bool {
        self.truncated
    }

    pub(crate) fn output(&self) -> ToolOutput {
        ToolOutput {
            text: self.text.clone(),
            truncated: self.truncated,
            exit_code: None,
            signal: None,
        }
    }
}

pub(crate) fn shown_text_output(mut text: String) -> ToolOutput {
    let cut = text.len() > SHOWN_OUTPUT_BYTES;
    if cut {
        let mut start = text.len() - SHOWN_OUTPUT_BYTES;
        while !text.is_char_boundary(start) {
            start += 1;
        }
        text.drain(..start);
    }
    ToolOutput {
        text,
        truncated: cut,
        exit_code: None,
        signal: None,
    }
}

pub(crate) fn terminal_output(snapshot: TerminalOutputResponse) -> ToolOutput {
    let exit = snapshot.exit_status.unwrap_or_default();
    let mut output = shown_text_output(snapshot.output);
    output.truncated |= snapshot.truncated;
    output.exit_code = exit.exit_code;
    output.signal = exit.signal;
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acp::terminals::TerminalExitStatus;

    #[test]
    fn long_output_keeps_its_tail_on_a_char_boundary() {
        let snapshot = TerminalOutputResponse {
            output: format!("é{}", "a".repeat(SHOWN_OUTPUT_BYTES - 1)),
            truncated: false,
            exit_status: Some(TerminalExitStatus {
                exit_code: Some(1),
                signal: None,
            }),
        };
        let output = terminal_output(snapshot);
        assert!(output.truncated);
        assert_eq!(output.text.len(), SHOWN_OUTPUT_BYTES - 1);
        assert_eq!(output.exit_code, Some(1));
    }
}
