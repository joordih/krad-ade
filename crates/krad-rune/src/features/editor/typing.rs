use rune::{Key, KeyEvent, Mods, TextEdit};

const TAB: &str = "\t";
const SPACES: &str = "        ";
const DEFAULT_INDENT: usize = 4;
const PAIRS: [(char, char); 3] = [('{', '}'), ('(', ')'), ('[', ']')];

fn unit(text: &str) -> &'static str {
    for line in text.split('\n') {
        if line.starts_with(TAB) {
            return TAB;
        }
        let spaces = leading(line).len();
        if (2..=SPACES.len()).contains(&spaces) && spaces < line.len() && spaces % 2 == 0 {
            return &SPACES[..spaces];
        }
    }
    &SPACES[..DEFAULT_INDENT]
}

fn leading(line: &str) -> &str {
    let code = line.trim_start_matches([' ', '\t']);
    &line[..line.len() - code.len()]
}

fn line_start(text: &str, byte: usize) -> usize {
    text[..byte].rfind('\n').map_or(0, |at| at + 1)
}

fn replace_lines(edit: &mut TextEdit, change: impl Fn(&str) -> String) -> bool {
    let (from, to) = edit.range();
    let start = line_start(&edit.text, from);
    let last = if to > from && edit.text[..to].ends_with('\n') {
        to - 1
    } else {
        to
    };
    let end = edit.text[last..]
        .find('\n')
        .map_or(edit.text.len(), |at| last + at);
    let before = &edit.text[start..end];
    let after = before
        .split('\n')
        .map(change)
        .collect::<Vec<_>>()
        .join("\n");
    if after == before {
        return false;
    }
    let collapsed = from == to;
    let shorter = before.len().saturating_sub(after.len());
    edit.undo_group(|edit| {
        edit.set_selection(start, end);
        edit.insert(&after);
    });
    if collapsed {
        let caret = from.saturating_sub(shorter).max(start);
        edit.set_selection(caret, caret);
    } else {
        edit.set_selection(start, start + after.len());
    }
    true
}

fn indent(edit: &mut TextEdit) -> bool {
    let unit = unit(&edit.text);
    if edit.has_extra_carets() || !edit.selected().contains('\n') {
        edit.insert(unit);
        return true;
    }
    replace_lines(edit, |line| {
        if line.is_empty() {
            String::new()
        } else {
            format!("{unit}{line}")
        }
    })
}

fn outdent(edit: &mut TextEdit) -> bool {
    if edit.has_extra_carets() {
        return false;
    }
    let width = match unit(&edit.text) {
        TAB => DEFAULT_INDENT,
        spaces => spaces.len(),
    };
    replace_lines(edit, |line| {
        line.strip_prefix(TAB)
            .unwrap_or_else(|| {
                let spaces = line.len() - line.trim_start_matches(' ').len();
                &line[spaces.min(width)..]
            })
            .to_owned()
    })
}

fn break_line(edit: &mut TextEdit) -> bool {
    if edit.has_extra_carets() {
        return false;
    }
    let (from, to) = edit.range();
    let before = &edit.text[line_start(&edit.text, from)..from];
    let indent = leading(before).to_owned();
    let opened = before.trim_end().chars().next_back();
    let pair = PAIRS.iter().find(|(open, _)| Some(*open) == opened);
    let deeper = pair.is_some() || opened == Some(':');
    if indent.is_empty() && !deeper {
        return false;
    }
    let mut text = format!("\n{indent}");
    if deeper {
        text.push_str(unit(&edit.text));
    }
    let caret = from + text.len();
    if pair.is_some_and(|(_, close)| edit.text[to..].starts_with(*close)) {
        text.push('\n');
        text.push_str(&indent);
    }
    edit.undo_group(|edit| edit.insert(&text));
    edit.set_selection(caret, caret);
    true
}

pub(crate) fn key(edit: &mut TextEdit, event: &KeyEvent) -> bool {
    let shift = Mods {
        shift: true,
        ..Mods::default()
    };
    match event.key {
        Key::Tab if event.mods == Mods::default() => indent(edit),
        Key::Tab if event.mods == shift => outdent(edit),
        Key::Enter if event.mods == Mods::default() => break_line(edit),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(edit: &mut TextEdit, key: Key, shift: bool) -> bool {
        super::key(
            edit,
            &KeyEvent {
                key,
                mods: Mods {
                    shift,
                    ..Mods::default()
                },
            },
        )
    }

    #[test]
    fn enter_keeps_the_indentation_and_opens_blocks() {
        let mut edit = TextEdit::new("fn a() {}");
        edit.set_selection(8, 8);
        assert!(press(&mut edit, Key::Enter, false));
        assert_eq!(edit.text, "fn a() {\n    \n}");
        assert_eq!(edit.focus, 13);
        edit.insert("let é;");
        assert!(press(&mut edit, Key::Enter, false));
        assert_eq!(edit.text, "fn a() {\n    let é;\n    \n}");
        edit.undo();
        edit.undo();
        edit.undo();
        assert_eq!(edit.text, "fn a() {}");
        let mut plain = TextEdit::new("word");
        assert!(!press(&mut plain, Key::Enter, false));
        let mut wide = TextEdit::new("  a:");
        assert!(press(&mut wide, Key::Enter, false));
        assert_eq!(wide.text, "  a:\n    ");
    }

    #[test]
    fn tab_indents_with_the_files_own_unit_and_shift_tab_undoes_it() {
        let mut edit = TextEdit::new("a\n\tb\n\nc\n");
        edit.set_selection(0, edit.text.len());
        assert!(press(&mut edit, Key::Tab, false));
        assert_eq!(edit.text, "\ta\n\t\tb\n\n\tc\n");
        assert!(press(&mut edit, Key::Tab, true));
        assert_eq!(edit.text, "a\n\tb\n\nc\n");
        assert!(press(&mut edit, Key::Tab, true));
        assert!(!press(&mut edit, Key::Tab, true));
        let mut spaces = TextEdit::new("x");
        spaces.set_selection(1, 1);
        assert!(press(&mut spaces, Key::Tab, false));
        assert_eq!(spaces.text, "x    ");
        let mut line = TextEdit::new("    word");
        line.set_selection(6, 6);
        assert!(press(&mut line, Key::Tab, true));
        assert_eq!((line.text.as_str(), line.focus), ("word", 2));
    }
}
