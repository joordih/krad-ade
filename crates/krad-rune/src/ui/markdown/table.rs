use rune::Align;

const CELL: char = '|';
const ESCAPED_CELL: &str = "\\|";
const LINE_BREAKS: [&str; 3] = ["<br>", "<br/>", "<br />"];

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Table {
    pub(crate) aligns: Vec<Align>,
    pub(crate) header: Vec<String>,
    pub(crate) rows: Vec<Vec<String>>,
}

fn code_end(rest: &str) -> Option<usize> {
    let ticks = rest.bytes().take_while(|byte| *byte == b'`').count();
    let (mark, inside) = rest.split_at(ticks);
    inside.find(mark).map(|at| ticks + at + ticks)
}

fn cell(source: &str) -> String {
    LINE_BREAKS
        .iter()
        .fold(source.trim().replace(ESCAPED_CELL, "|"), |text, mark| {
            text.replace(mark, "\n")
        })
}

fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix(CELL).unwrap_or(line);
    let mut cells = Vec::new();
    let (mut start, mut at) = (0, 0);
    while let Some(ch) = line[at..].chars().next() {
        let step = match ch {
            '`' => code_end(&line[at..]).unwrap_or(1),
            '\\' if line[at + 1..].starts_with(CELL) => ESCAPED_CELL.len(),
            CELL => {
                cells.push(cell(&line[start..at]));
                start = at + 1;
                1
            }
            _ => ch.len_utf8(),
        };
        at += step;
    }
    if !line[start..].trim().is_empty() {
        cells.push(cell(&line[start..]));
    }
    cells
}

fn alignment(cell: &str) -> Option<Align> {
    let dashes = cell.trim_matches(':');
    if dashes.is_empty() || dashes.bytes().any(|byte| byte != b'-') {
        return None;
    }
    Some(match (cell.starts_with(':'), cell.ends_with(':')) {
        (true, true) => Align::Center,
        (false, true) => Align::End,
        _ => Align::Start,
    })
}

pub(super) fn is_row(line: &str) -> bool {
    line.contains(CELL)
}

pub(super) fn opens_row(line: &str) -> bool {
    line.trim_start().starts_with(CELL)
}

fn fitted(mut row: Vec<String>, columns: usize) -> Vec<String> {
    row.resize(columns, String::new());
    row
}

impl Table {
    pub(super) fn parse(lines: &[&str]) -> Option<(Self, usize)> {
        let [head, divider, body @ ..] = lines else {
            return None;
        };
        if !is_row(head) || !is_row(divider) {
            return None;
        }
        let header = cells(head);
        let aligns: Vec<Align> = cells(divider)
            .iter()
            .map(|cell| alignment(cell))
            .collect::<Option<_>>()?;
        if aligns.is_empty() || aligns.len() != header.len() {
            return None;
        }
        let rows: Vec<Vec<String>> = body
            .iter()
            .take_while(|line| is_row(line))
            .map(|line| fitted(cells(line), aligns.len()))
            .collect();
        let used = rows.len() + 2;
        Some((
            Self {
                aligns,
                header,
                rows,
            },
            used,
        ))
    }

    pub(crate) fn source(&self) -> String {
        let line = |cells: &[String]| {
            let cells: Vec<String> = cells
                .iter()
                .map(|cell| {
                    cell.replace(CELL, ESCAPED_CELL)
                        .replace('\n', LINE_BREAKS[0])
                })
                .collect();
            format!("| {} |", cells.join(" | "))
        };
        let divider: Vec<String> = self
            .aligns
            .iter()
            .map(|align| {
                match align {
                    Align::Center => ":-:",
                    Align::End => "--:",
                    Align::Start => "---",
                }
                .to_owned()
            })
            .collect();
        [line(&self.header), line(&divider)]
            .into_iter()
            .chain(self.rows.iter().map(|row| line(row)))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_reads_its_alignments_and_fits_every_row_to_the_header() {
        let lines = [
            "| Crate | Role | Lines |",
            "|:------|:----:|------:|",
            "| `a|b` | x \\| y | 12 |",
            "| short |",
            "after",
        ];
        let Some((table, used)) = Table::parse(&lines) else {
            unreachable!("the lines are a table");
        };
        assert_eq!(used, 4);
        assert_eq!(table.aligns, [Align::Start, Align::Center, Align::End]);
        assert_eq!(table.header, ["Crate", "Role", "Lines"]);
        assert_eq!(table.rows[0], ["`a|b`", "x | y", "12"]);
        assert_eq!(table.rows[1], ["short", "", ""]);
    }

    #[test]
    fn prose_with_pipes_is_not_a_table() {
        assert_eq!(Table::parse(&["a | b", "c | d"]), None);
        assert_eq!(Table::parse(&["| a | b |", "| --- |"]), None);
        assert_eq!(Table::parse(&["| a |"]), None);
    }

    #[test]
    fn a_copied_table_reads_back_as_the_same_table() {
        let lines = ["| a | b |", "|:-:|--:|", "| x \\| y | one<br>two |"];
        let Some((table, _)) = Table::parse(&lines) else {
            unreachable!("the lines are a table");
        };
        let source = table.source();
        let copied: Vec<&str> = source.lines().collect();
        assert_eq!(Table::parse(&copied).map(|(copy, _)| copy), Some(table));
    }
}
