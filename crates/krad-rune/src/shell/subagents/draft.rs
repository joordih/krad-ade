use rune::TextEdit;

const BREAK: &str = "\n\n";
const LINE_BREAK: char = '\n';

#[derive(Default)]
pub(super) struct Returned(Option<Mark>);

struct Mark {
    end: usize,
    text: String,
}

fn followed_end(end: usize, before: &str, after: &str) -> usize {
    let start: usize = before
        .chars()
        .zip(after.chars())
        .take_while(|(old, new)| old == new)
        .map(|(old, _)| old.len_utf8())
        .sum();
    if end <= start {
        return end;
    }
    let tail: usize = before[start..]
        .chars()
        .rev()
        .zip(after[start..].chars().rev())
        .take_while(|(old, new)| old == new)
        .map(|(old, _)| old.len_utf8())
        .sum();
    after.len() - tail.min(before.len() - end)
}

fn line_end(text: &str, at: usize) -> usize {
    let (before, after) = text.split_at(at);
    if before.is_empty() || before.ends_with(LINE_BREAK) {
        return at;
    }
    after.find(LINE_BREAK).map_or(text.len(), |next| at + next)
}

impl Returned {
    pub(super) fn follow_edits(&mut self, now: &str) {
        let Some(mark) = &mut self.0 else {
            return;
        };
        if mark.text != now {
            mark.end = followed_end(mark.end, &mark.text, now);
            now.clone_into(&mut mark.text);
        }
    }

    pub(super) fn give_back(&mut self, edit: &mut TextEdit, refused: &str) {
        self.follow_edits(&edit.text);
        let after = self.0.as_ref().map_or(0, |mark| mark.end);
        let at = line_end(&edit.text, after);
        let (kept, rest) = edit.text.split_at(at);
        let trimmed = kept.trim_end_matches(LINE_BREAK);
        let is_first = trimmed.trim().is_empty();
        let from = if is_first { 0 } else { trimmed.len() };
        let mut to = at;
        if !is_first {
            to += rest.len() - rest.trim_start_matches(LINE_BREAK).len();
        }
        let is_last = rest.trim().is_empty();
        if is_last {
            to = edit.text.len();
        }
        let mut text = String::new();
        if !is_first {
            text.push_str(BREAK);
        }
        text.push_str(refused);
        let end = from + text.len();
        if !is_last {
            text.push_str(BREAK);
        }
        edit.set_selection(from, to);
        edit.insert(&text);
        self.0 = Some(Mark {
            end,
            text: edit.text.clone(),
        });
    }
}
