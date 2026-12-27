use rune::TextEdit;

const BREAK: &str = "\n\n";
const LINE_BREAK: char = '\n';

#[derive(Default)]
pub(super) struct Draft {
    pub(super) edit: TextEdit,
    returned: Option<Returned>,
}

struct Returned {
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

impl Draft {
    pub(super) fn clear(&mut self) {
        self.edit.replace_text("");
        self.returned = None;
    }

    pub(super) fn follow_edits(&mut self) {
        let Some(returned) = &mut self.returned else {
            return;
        };
        if returned.text != self.edit.text {
            returned.end = followed_end(returned.end, &returned.text, &self.edit.text);
            returned.text.clone_from(&self.edit.text);
        }
    }

    pub(super) fn give_back(&mut self, refused: &str) {
        self.follow_edits();
        let after = self.returned.as_ref().map_or(0, |returned| returned.end);
        let (kept, rest) = self.edit.text.split_at(line_end(&self.edit.text, after));
        let kept = kept.trim_end_matches(LINE_BREAK);
        let mut text = String::new();
        let mut rest = rest;
        if !kept.trim().is_empty() {
            text.push_str(kept);
            text.push_str(BREAK);
            rest = rest.trim_start_matches(LINE_BREAK);
        }
        text.push_str(refused);
        let end = text.len();
        if !rest.trim().is_empty() {
            text.push_str(BREAK);
            text.push_str(rest);
        }
        self.returned = Some(Returned {
            end,
            text: text.clone(),
        });
        self.edit.replace_text(text);
    }
}
