use krad_domain::ChatEvent;

#[derive(Debug, Default)]
struct Open {
    heard: String,
    shown: usize,
}

#[derive(Debug, Default)]
pub(crate) struct StreamedText(Option<Open>);

impl StreamedText {
    pub(crate) fn begin(&mut self) {
        self.0 = Some(Open::default());
    }

    pub(crate) fn forget(&mut self) {
        self.0 = None;
    }

    pub(crate) fn piece(&mut self, piece: &str) -> Option<ChatEvent> {
        let open = self.0.as_mut()?;
        open.heard.push_str(piece);
        if piece.is_empty() || open.heard.trim().is_empty() {
            return None;
        }
        let first = open.shown == 0;
        let news = open.heard[open.shown..].to_owned();
        open.shown = open.heard.len();
        Some(if first {
            ChatEvent::Text(news)
        } else {
            ChatEvent::TextDelta(news)
        })
    }

    pub(crate) fn finish(&mut self, whole: &str) -> Option<ChatEvent> {
        let shown = self.0.take().filter(|open| open.shown > 0);
        let Some(open) = shown else {
            return (!whole.trim().is_empty()).then(|| ChatEvent::Text(whole.to_owned()));
        };
        whole
            .strip_prefix(&open.heard)
            .filter(|rest| !rest.is_empty())
            .map(|rest| ChatEvent::TextDelta(rest.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(piece: &str) -> ChatEvent {
        ChatEvent::Text(piece.to_owned())
    }

    fn delta(piece: &str) -> ChatEvent {
        ChatEvent::TextDelta(piece.to_owned())
    }

    #[test]
    fn a_streamed_block_opens_with_text_and_is_not_repeated_when_it_ends() {
        let mut streamed = StreamedText::default();
        streamed.begin();
        assert_eq!(streamed.piece("\n"), None);
        assert_eq!(streamed.piece("Clean"), Some(text("\nClean")));
        assert_eq!(streamed.piece(" tree"), Some(delta(" tree")));
        assert_eq!(streamed.finish("\nClean tree."), Some(delta(".")));
        assert_eq!(streamed.finish("Next."), Some(text("Next.")));
    }

    #[test]
    fn a_block_joined_halfway_waits_for_its_whole_text() {
        let mut streamed = StreamedText::default();
        assert_eq!(streamed.piece("tree"), None);
        assert_eq!(streamed.finish("Clean tree"), Some(text("Clean tree")));
        streamed.begin();
        assert_eq!(streamed.finish("  "), None);
        streamed.begin();
        assert_eq!(streamed.piece("Shown"), Some(text("Shown")));
        assert_eq!(streamed.finish("Shown"), None);
    }
}
