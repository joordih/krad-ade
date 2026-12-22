use super::{caption, font, open, row, El, Model, State, SUB};
use krad_domain::VAULT_DIR;
use rune::tok::Family;
use std::path::{Component, Path};

pub(super) const HEIGHT: f32 = 24.;

fn target(value: &str) -> Option<(&Path, Option<usize>)> {
    let source = value.trim().strip_prefix("./").unwrap_or(value.trim());
    let (path, line) = if let Some((path, number)) =
        source.rsplit_once("#L").or_else(|| source.rsplit_once(':'))
    {
        let line = number.parse::<usize>().ok().filter(|n| *n > 0)?;
        (path, Some(line))
    } else {
        (source, None)
    };
    if path.is_empty()
        || path.ends_with('/')
        || path.contains([':', '#', '\\', '?'])
        || path.chars().any(char::is_control)
    {
        return None;
    }
    let path = Path::new(path);
    path.components()
        .all(|c| matches!(c, Component::Normal(_)))
        .then_some((path, line))
}

impl Model {
    pub(crate) fn reveal_source(&self, index: usize, tx: &mut rune::Tx) {
        if let Some(note) = self
            .selected
            .and_then(|loc| self.vault.notes().get(loc.note))
        {
            tx.scroll_center_unless_visible_in_instant(
                format!("inspector-Outline-{}", note.path),
                format!("outline-rows-{}", self.headings.len() + 1 + index),
            );
            tx.focus(format!("note-source-{index}"), tx.focus_visible());
        }
    }
}

pub(super) fn item(model: &Model, index: usize) -> Option<El> {
    let source = model.provenance.sources.get(index)?;
    let row = row()
        .key(format!("note-source-{index}"))
        .h(HEIGHT)
        .px(6.)
        .center_y()
        .radius(5.)
        .child(
            caption(source, 12., SUB)
                .font(font(12., 400.).family(Family::Mono))
                .min_w(0.)
                .shrink()
                .truncate()
                .help(source.clone()),
        );
    let Some((path, line)) = target(source) else {
        return Some(row);
    };
    let note = path
        .strip_prefix(VAULT_DIR)
        .ok()
        .and_then(Path::to_str)
        .and_then(|path| model.vault.position(path));
    let row = row.role("button").label(format!("Open {source}"));
    if let Some(note) = note.filter(|_| line.is_none()) {
        return Some(open(row, note));
    }
    let relative = path.to_owned();
    Some(
        row.focusable(true)
            .hover_fill(crate::ui::theme::wash().alpha(0.06))
            .on_press(move |s: &mut State| s.home.open_note_source(index, &relative, line)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_project_paths_and_positive_line_numbers_are_actionable() {
        for value in [
            "../escape.rs",
            "a/../b",
            "/tmp/x",
            "C:/tmp/x",
            "https://example.org",
            "file:///tmp/x",
            "src/lib.rs:0",
            "src/main.rs#L-1",
            "src/",
            "",
        ] {
            assert!(target(value).is_none(), "{value}");
        }
        for value in ["src/main.rs:33", "./src/main.rs#L33"] {
            assert_eq!(target(value), Some((Path::new("src/main.rs"), Some(33))));
        }
        assert_eq!(
            target("src/Read me.md"),
            Some((Path::new("src/Read me.md"), None))
        );
    }
}
