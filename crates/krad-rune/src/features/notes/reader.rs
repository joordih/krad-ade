use super::{
    markdown::{self, Block},
    navigation, Heading, State, VaultNote,
};
use rune::{col, el, El, GrowthSpec};
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Debug, Default)]
pub(super) struct Reader {
    pub(super) images: super::images::Visible,
    blocks: Vec<Block>,
    starts: Vec<usize>,
    source_rows: Vec<usize>,
    count: usize,
    version: u64,
}

impl Reader {
    pub(super) fn new(note: &VaultNote, headings: &[Heading]) -> Self {
        let (blocks, source_rows) = markdown::parse(&note.body, &note.title, headings);
        let mut hash = DefaultHasher::new();
        let mut starts = Vec::with_capacity(blocks.len());
        let mut count = 0;
        for block in &blocks {
            starts.push(count);
            if let Block::Heading(_, _, line) = block {
                (count, line).hash(&mut hash);
            }
            count += block.row_count();
        }
        debug_assert_eq!(count, source_rows.len());
        Self {
            source_rows,
            starts,
            count,
            blocks,
            version: hash.finish(),
            images: super::images::Visible::default(),
        }
    }

    pub(super) fn source_row(&self, line: usize) -> Option<usize> {
        self.source_rows
            .partition_point(|&start| start <= line)
            .checked_sub(1)
    }

    pub(super) fn source_key(&self, line: usize) -> String {
        let Some(row) = self.source_row(line) else {
            return navigation::TITLE.to_owned();
        };
        match self.at(row) {
            Some((Block::Heading(_, _, heading), 0)) => navigation::heading_key(*heading),
            _ => format!("note-block-{row}"),
        }
    }

    fn at(&self, row: usize) -> Option<(&Block, usize)> {
        if row >= self.count {
            return None;
        }
        let index = self
            .starts
            .partition_point(|&start| start <= row)
            .checked_sub(1)?;
        Some((&self.blocks[index], row - self.starts[index]))
    }

    pub(super) fn rows(&self) -> Option<El> {
        if self.blocks.is_empty() {
            return None;
        }
        Some(
            col()
                .key("note-blocks")
                .w_full()
                .growth(GrowthSpec::default())
                .virtual_rows_version(self.version)
                .virtual_rows(
                    self.count,
                    32.,
                    |s: &State, i| match s.home.notes().and_then(|m| m.reader.at(i)) {
                        Some((Block::Heading(_, _, line), 0)) => {
                            navigation::heading_key(*line).into()
                        }
                        _ => format!("note-block-{i}").into(),
                    },
                    |s: &State, i| {
                        let Some(model) = s.home.notes() else {
                            return el();
                        };
                        let Some((block, offset)) = model.reader.at(i) else {
                            return el();
                        };
                        let gap = if offset == 0 && i != 0 { 14. } else { 0. };
                        let mut content = block.render_row(model, offset);
                        if !matches!(block, Block::Heading(..))
                            && model.selected.and_then(|loc| loc.row(&model.reader)) == Some(i)
                        {
                            content = col()
                                .w_full()
                                .radius(5.)
                                .fill(crate::ui::theme::wash().alpha(0.08))
                                .child(content);
                        }
                        col().w_full().pt(gap).child(content)
                    },
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        features::notes::{Inspector, Model},
        test_support::press,
        WINDOW,
    };
    use krad_domain::{EnvironmentData, EnvironmentName, Note};
    use rune::{Env, Runtime};

    #[test]
    fn source_rows_follow_wrapped_paragraphs_code_tables_and_quotes() {
        let body="# Guide\n\none\ntwo\n\n## Section\n\n> one\n>\n> two\n\n| A |\n|---|\n| B |\n\n~~~\n1\n2\n3\n4\n5\n6\n7\n8\n9\n~~~";
        let model = Model::from_notes(vec![("guide.md".into(), Note::parse(body))]);
        let reader = &model.reader;
        assert_eq!(reader.source_key(0), navigation::TITLE);
        assert_eq!(reader.source_key(3), "note-block-0");
        assert_eq!(reader.source_key(5), "note-heading-5");
        assert_eq!(reader.source_key(9), "note-block-3");
        assert_eq!(reader.source_key(13), "note-block-5");
        assert_eq!(reader.source_key(24), "note-block-7");
    }

    fn scene(body: &str) -> Runtime<State> {
        let mut model = Model::from_notes(vec![("Guide.md".into(), Note::parse(body))]);
        model.inspector = Inspector::Outline;
        let mut state = State::default();
        let mut env = EnvironmentData::empty(EnvironmentName::new("local".into()));
        env.add_group(std::env::temp_dir(), None);
        state.home.set_notes(model, env);
        let mut rt = Runtime::new(
            state,
            crate::view,
            WINDOW,
            Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.set_strict_keys(true);
        rt.frame(0.);
        rt
    }

    #[test]
    fn large_tables_and_code_share_one_scroll_and_keep_heading_targets() -> Result<(), &'static str>
    {
        let body=format!(
            "# Guide\n| Block | Destination |\n| --- | --- |\n{}## Code sample\n```rust\n{}```\n## End\nFinal paragraph",
            "| **Region** | [[Guide]] |\n".repeat(5000),
            "let count: usize = 42; // result\n".repeat(5000)
        );
        let mut rt = scene(&body);
        let table = "note-block-0";
        let code = "note-heading-5003";
        let last = "note-heading-10006";
        assert!(rt.find(table).is_some());
        assert!(rt.find(code).is_none());
        assert!(rt.find(last).is_none());
        press(&mut rt, "outline-5003");
        assert!(rt.find(table).is_none());
        assert!(rt.find(code).is_some());
        assert!(rt.find("note-block-5002").is_some());
        assert!(rt.find("note-block-5314").is_none());
        press(&mut rt, "outline-10006");
        assert!(rt.find(last).is_some());
        assert!(rt.find(code).is_none());
        press(&mut rt, "Previous note");
        assert!(rt.find(code).is_some());
        let reader = &rt.state.home.notes().ok_or("notes")?.reader;
        let Some((Block::Table(rows), 0)) = reader.at(0) else {
            return Err("table");
        };
        let shown = rows.iter().filter(|row| row[0].ready()).count();
        assert!((1..200).contains(&shown), "formatted {shown} rows");
        assert!(matches!(reader.at(5626), Some((Block::Code { .. }, 624))));
        assert!(matches!(
            reader.at(5627),
            Some((Block::Heading(_, _, 10006), 0))
        ));
        Ok(())
    }

    #[test]
    fn outline_and_history_reveal_distant_blocks_without_formatting_the_whole_note(
    ) -> Result<(), &'static str> {
        let body = format!(
            "# Guide\n{}## End\nFinal paragraph",
            "**Read** the [[Guide]].\n\n".repeat(5000)
        );
        let mut rt = scene(&body);
        let first = "note-block-0";
        let last = "note-heading-10001";
        assert!(rt.find(first).is_some());
        assert!(rt.find(last).is_none());
        press(&mut rt, "outline-10001");
        assert!(rt.find(first).is_none());
        assert!(rt.find(last).is_some());
        press(&mut rt, "Previous note");
        assert!(rt.find(first).is_some());
        press(&mut rt, "Next note");
        assert!(rt.find(last).is_some());
        let blocks = &rt.state.home.notes().ok_or("notes")?.reader.blocks;
        let ready = blocks
            .iter()
            .filter(|block| matches!(block,Block::Text(text) if text.ready()))
            .count();
        assert!((1..200).contains(&ready), "formatted {ready} paragraphs");
        Ok(())
    }
}
