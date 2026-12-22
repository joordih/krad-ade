use super::table::Table;

const FENCE_MARKS: [char; 2] = ['`', '~'];
const FENCE_LENGTH: usize = 3;
const BULLETS: [&str; 3] = ["- ", "* ", "+ "];
const TASK_OPEN: &str = "[ ] ";
const TASKS_DONE: [&str; 2] = ["[x] ", "[X] "];
const RULE_MARKS: [char; 3] = ['-', '*', '_'];
const RULE_LENGTH: usize = 3;
const MAX_HEADING_LEVEL: usize = 6;
const MAX_NUMBER_DIGITS: usize = 9;
const MAX_NESTING: usize = 8;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Marker {
    Bullet,
    Number(String),
    Task { done: bool },
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) marker: Marker,
    pub(crate) blocks: Vec<Block>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Block {
    Text(String),
    Heading(usize, String),
    Code { language: String, code: String },
    List(Vec<Item>),
    Quote(Vec<Block>),
    Table(Table),
    Rule,
}

struct Fence<'a> {
    mark: char,
    length: usize,
    indent: usize,
    language: &'a str,
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn dedent(line: &str, columns: usize) -> &str {
    &line[indent(line).min(columns)..]
}

fn fence(line: &str) -> Option<Fence<'_>> {
    let text = line.trim_start();
    let mark = text.chars().next().filter(|ch| FENCE_MARKS.contains(ch))?;
    let info = text.trim_start_matches(mark);
    let length = text.len() - info.len();
    let is_inline = mark == '`' && info.contains(mark);
    (length >= FENCE_LENGTH && !is_inline).then(|| Fence {
        mark,
        length,
        indent: indent(line),
        language: info.split_whitespace().next().unwrap_or_default(),
    })
}

impl Fence<'_> {
    fn is_closed_by(&self, line: &str) -> bool {
        let line = line.trim();
        line.len() >= self.length && line.chars().all(|ch| ch == self.mark)
    }

    fn block(&self, lines: &[&str]) -> (Block, usize) {
        let closing = lines.iter().position(|line| self.is_closed_by(line));
        let inside = &lines[..closing.unwrap_or(lines.len())];
        let code: Vec<&str> = inside
            .iter()
            .map(|line| dedent(line, self.indent))
            .collect();
        let block = Block::Code {
            language: self.language.to_lowercase(),
            code: code.join("\n"),
        };
        (block, inside.len() + usize::from(closing.is_some()))
    }
}

fn heading(line: &str) -> Option<Block> {
    let level = line.bytes().take_while(|byte| *byte == b'#').count();
    if level == 0 || level > MAX_HEADING_LEVEL {
        return None;
    }
    let title = line[level..].strip_prefix(' ')?.trim();
    let title = title.trim_end_matches('#').trim_end();
    (!title.is_empty()).then(|| Block::Heading(level, title.to_owned()))
}

fn is_rule(line: &str) -> bool {
    let marks: String = line.chars().filter(|ch| !ch.is_whitespace()).collect();
    marks.len() >= RULE_LENGTH
        && RULE_MARKS
            .iter()
            .any(|mark| marks.chars().all(|ch| ch == *mark))
}

fn marker(line: &str) -> Option<(Marker, usize)> {
    if is_rule(line) {
        return None;
    }
    let text = line.trim_start();
    if let Some(rest) = BULLETS.iter().find_map(|bullet| text.strip_prefix(bullet)) {
        let offset = line.len() - rest.len();
        if rest.starts_with(TASK_OPEN) {
            return Some((Marker::Task { done: false }, offset + TASK_OPEN.len()));
        }
        if TASKS_DONE.iter().any(|done| rest.starts_with(done)) {
            return Some((Marker::Task { done: true }, offset + TASK_OPEN.len()));
        }
        return Some((Marker::Bullet, offset));
    }
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 || digits > MAX_NUMBER_DIGITS {
        return None;
    }
    let rest = text[digits..]
        .strip_prefix(". ")
        .or_else(|| text[digits..].strip_prefix(") "))?;
    let number = Marker::Number(text[..=digits].to_owned());
    Some((number, line.len() - rest.len()))
}

fn starts_block(line: &str) -> bool {
    fence(line).is_some()
        || heading(line).is_some()
        || marker(line).is_some()
        || quoted(line).is_some()
        || is_rule(line)
}

fn quoted(line: &str) -> Option<&str> {
    let rest = line.trim_start().strip_prefix('>')?;
    Some(rest.strip_prefix(' ').unwrap_or(rest))
}

fn item_lines(lines: &[&str], outer: usize) -> usize {
    let mut used = 0;
    let mut after_blank = false;
    for (at, line) in lines.iter().enumerate() {
        if line.trim().is_empty() {
            after_blank = true;
            continue;
        }
        let belongs = indent(line) > outer || (!after_blank && !starts_block(line));
        if !belongs {
            break;
        }
        after_blank = false;
        used = at + 1;
    }
    used
}

fn list(lines: &[&str], depth: usize) -> (Block, usize) {
    let mut items = Vec::new();
    let mut at = 0;
    let outer = indent(lines[0]);
    while let Some(line) = lines.get(at) {
        if line.trim().is_empty() {
            let next = lines[at..].iter().find(|line| !line.trim().is_empty());
            if next.is_none_or(|next| marker(next).is_none() || indent(next) > outer + 1) {
                break;
            }
            at += 1;
            continue;
        }
        let Some((marker, content)) = marker(line) else {
            break;
        };
        let used = item_lines(&lines[at + 1..], outer);
        let mut inside = vec![&line[content..]];
        inside.extend(
            lines[at + 1..=at + used]
                .iter()
                .map(|line| dedent(line, content)),
        );
        items.push(Item {
            marker,
            blocks: parse(&inside, depth + 1),
        });
        at += used + 1;
    }
    (Block::List(items), at)
}

fn quote(lines: &[&str], depth: usize) -> (Block, usize) {
    let inside: Vec<&str> = lines.iter().map_while(|line| quoted(line)).collect();
    (Block::Quote(parse(&inside, depth + 1)), inside.len())
}

fn flush(blocks: &mut Vec<Block>, paragraph: &mut Vec<&str>) {
    let text = paragraph.join("\n");
    if !text.trim().is_empty() {
        blocks.push(Block::Text(text));
    }
    paragraph.clear();
}

fn block(lines: &[&str], depth: usize) -> Option<(Block, usize)> {
    let line = lines[0];
    if let Some(fence) = fence(line) {
        let (block, used) = fence.block(&lines[1..]);
        return Some((block, used + 1));
    }
    if let Some(heading) = heading(line) {
        return Some((heading, 1));
    }
    if is_rule(line) {
        return Some((Block::Rule, 1));
    }
    if let Some((table, used)) = Table::parse(lines) {
        return Some((Block::Table(table), used));
    }
    if depth >= MAX_NESTING {
        return None;
    }
    if quoted(line).is_some() {
        return Some(quote(lines, depth));
    }
    marker(line).map(|_| list(lines, depth))
}

fn parse(lines: &[&str], depth: usize) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut paragraph = Vec::new();
    let mut at = 0;
    while let Some(line) = lines.get(at) {
        if line.trim().is_empty() {
            flush(&mut blocks, &mut paragraph);
            at += 1;
        } else if let Some((block, used)) = block(&lines[at..], depth) {
            flush(&mut blocks, &mut paragraph);
            blocks.push(block);
            at += used;
        } else {
            paragraph.push(*line);
            at += 1;
        }
    }
    flush(&mut blocks, &mut paragraph);
    blocks
}

pub(crate) fn blocks(text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.lines().collect();
    parse(&lines, 0)
}

#[cfg(test)]
#[path = "blocks_tests.rs"]
mod tests;
