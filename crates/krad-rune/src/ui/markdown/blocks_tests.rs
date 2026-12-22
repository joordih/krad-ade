use super::*;

fn text(value: &str) -> Block {
    Block::Text(value.into())
}

fn code(language: &str, value: &str) -> Block {
    Block::Code {
        language: language.into(),
        code: value.into(),
    }
}

fn item(marker: Marker, blocks: Vec<Block>) -> Item {
    Item { marker, blocks }
}

#[test]
fn headings_code_fences_and_paragraphs_become_blocks() {
    let source =
        "## Plan\nFirst line\nsecond line\n\nNew\n```rust\nfn main() {}\n```\n### Next ##\nDone";
    assert_eq!(
        blocks(source),
        [
            Block::Heading(2, "Plan".into()),
            text("First line\nsecond line"),
            text("New"),
            code("rust", "fn main() {}"),
            Block::Heading(3, "Next".into()),
            text("Done"),
        ]
    );
}

#[test]
fn a_fence_still_streaming_shows_its_code_so_far() {
    assert_eq!(
        blocks("Here:\n```\nlet a = 1;"),
        [text("Here:"), code("", "let a = 1;")]
    );
}

#[test]
fn a_longer_fence_keeps_the_fences_inside_it() {
    assert_eq!(
        blocks("````md\n```sh\nls\n```\n````\nafter"),
        [code("md", "```sh\nls\n```"), text("after")]
    );
    assert_eq!(blocks("```a``` is inline"), [text("```a``` is inline")]);
}

#[test]
fn lists_nest_and_keep_their_numbers_tasks_and_code() {
    let source = "1. one\n   - inner\n     more\n2. two\n\n   ```sh\n   ls\n   ```\n\n10) ten\n- [x] done\n- [ ] open";
    assert_eq!(
        blocks(source),
        [Block::List(vec![
            item(
                Marker::Number("1.".into()),
                vec![
                    text("one"),
                    Block::List(vec![item(Marker::Bullet, vec![text("inner\nmore")])]),
                ],
            ),
            item(
                Marker::Number("2.".into()),
                vec![text("two"), code("sh", "ls")],
            ),
            item(Marker::Number("10)".into()), vec![text("ten")]),
            item(Marker::Task { done: true }, vec![text("done")]),
            item(Marker::Task { done: false }, vec![text("open")]),
        ])]
    );
}

#[test]
fn a_paragraph_after_a_list_is_not_part_of_it() {
    assert_eq!(
        blocks("- one\n- two\n\nAfter\n#hashtag"),
        [
            Block::List(vec![
                item(Marker::Bullet, vec![text("one")]),
                item(Marker::Bullet, vec![text("two")]),
            ]),
            text("After\n#hashtag"),
        ]
    );
}

#[test]
fn quotes_hold_blocks_and_rules_are_not_bullets() {
    assert_eq!(
        blocks("> **Note**\n> - a\n>\n> end\n\n---\n* * *"),
        [
            Block::Quote(vec![
                text("**Note**"),
                Block::List(vec![item(Marker::Bullet, vec![text("a")])]),
                text("end"),
            ]),
            Block::Rule,
            Block::Rule,
        ]
    );
}

#[test]
fn a_table_ends_the_paragraph_before_it() {
    let parsed = blocks("Crates:\n| a | b |\n|---|---|\n| 1 | 2 |\n\nDone");
    assert!(matches!(
        parsed.as_slice(),
        [Block::Text(_), Block::Table(table), Block::Text(_)] if table.rows.len() == 1
    ));
}

#[test]
fn deep_nesting_stops_instead_of_recursing_forever() {
    let source = "> ".repeat(200) + "end";
    assert_eq!(blocks(&source).len(), 1);
}
