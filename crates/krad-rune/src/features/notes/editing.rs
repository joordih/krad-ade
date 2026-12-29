use std::path::{Path, PathBuf};

use krad_domain::{Note, VaultIndex, VaultNote, VAULT_DIR};

use rune::Tx;

use super::{c, caption, el, navigation, row, space, El, Model, State, FG, INSET, MUTED};

const PILL: u32 = 0x2e_2e_2e;
const MODE_WIDTH: f32 = 72.;
const MODE_HEIGHT: f32 = 26.;
const MODES: &str = "note-modes";

fn active_key(name: &str) -> String {
    format!("active-{name}")
}

fn mode_switch(relative: &Path, editing: bool, enabled: bool) -> El {
    let mut toggle = row()
        .key(MODES)
        .padding(2.)
        .radius(7.)
        .fill(c(INSET))
        .child(
            el().key("note-mode")
                .absolute(if editing { MODE_WIDTH + 2. } else { 2. }, 2.)
                .size(MODE_WIDTH, MODE_HEIGHT)
                .radius(5.)
                .fill(c(PILL))
                .frame_motion(crate::ui::motion::SNAP),
        );
    for (name, edit) in [("Read", false), ("Edit", true)] {
        let active = edit == editing;
        let mut button = row()
            .key(if active {
                active_key(name)
            } else if edit && !enabled {
                format!("disabled-{name}")
            } else {
                name.into()
            })
            .label(name)
            .role("button")
            .center()
            .size(MODE_WIDTH, MODE_HEIGHT)
            .child(caption(name, 13., if active { FG } else { MUTED }));
        if active {
            button = button.focusable(true);
        } else if !edit || enabled {
            let path = relative.to_owned();
            button = button
                .focusable(true)
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    let Some(model) = s.home.notes_mut() else {
                        return;
                    };
                    model.editing = edit;
                    if edit {
                        s.home.drafts.edit(&path);
                    }
                    if tx.focus_within(MODES) {
                        tx.focus(active_key(name), tx.focus_visible());
                    }
                });
        } else if edit && !enabled {
            button = button.help("Editing requires a connected workspace");
        }
        toggle = toggle.child(button);
    }
    toggle
}

fn inspector_button(model: &Model) -> El {
    static PANEL: rune::Icon = rune::Icon::svg(
        "notes-panel",
        r#"<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><rect x="1.5" y="2.5" width="13" height="11" rx="2"/><path d="M10 3v10"/></svg>"#,
    );
    crate::ui::button(
        "Toggle note inspector",
        crate::ui::glyphs::Glyph::Panel.or(&PANEL),
    )
    .role("button")
    .expanded(!model.inspector_hidden)
    .help(if model.inspector_hidden {
        "Show note inspector"
    } else {
        "Hide note inspector"
    })
    .on_press(|s: &mut State| {
        if let Some(notes) = s.home.notes_mut() {
            notes.toggle_inspector();
        }
    })
}

pub(super) fn header(
    model: &Model,
    note: &VaultNote,
    edits: &crate::features::drafts::Model,
    relative: &Path,
    editing: bool,
) -> El {
    let mut header = row()
        .key("note-header")
        .pl(20.)
        .pr(12.)
        .h(48.)
        .gap(8.)
        .center_y();
    if let Some(arrows) = navigation::arrows(model) {
        header = header.child(arrows.key("note-history"));
    }
    if !note.folder().is_empty() {
        header = header.child(
            caption(&format!("{} /", note.folder()), 13., MUTED)
                .key("note-folder")
                .min_w(0.)
                .shrink()
                .truncate(),
        );
    }
    header = header
        .child(caption(&note.title, 13., FG).min_w(0.).shrink().truncate())
        .child(space());
    if editing {
        header = header.child(
            edits
                .button(relative)
                .key("draft-actions")
                .frame_motion(crate::ui::motion::INSTANT),
        );
    }
    header
        .child(mode_switch(relative, editing, edits.can_edit(relative)))
        .child(inspector_button(model))
}

impl Model {
    pub(super) fn from_notes(notes: Vec<(String, Note)>) -> Self {
        let properties = notes
            .iter()
            .filter(|(_, note)| !note.properties.is_empty())
            .map(|(path, note)| (path.clone(), note.properties.clone()))
            .collect();
        let mut model = Self {
            vault: VaultIndex::new(notes).into(),
            properties,
            ..Self::default()
        };
        model.select(0);
        model
    }

    pub(crate) fn selected_path(&self) -> Option<PathBuf> {
        let note = self.vault.notes().get(self.selected?.note)?;
        Some(Path::new(VAULT_DIR).join(&note.path))
    }

    pub(crate) fn reload_saved(&mut self, relative: &Path, text: &str) {
        let Ok(path) = relative.strip_prefix(VAULT_DIR) else {
            return;
        };
        let Some(path) = path.to_str() else { return };
        #[cfg(windows)]
        let normalized = path.replace('\\', "/");
        #[cfg(windows)]
        let path = normalized.as_str();
        let Some(index) = self.vault.position(path) else {
            return;
        };
        let saved = Note::parse(text);
        if saved.properties.is_empty() {
            self.properties.remove(path);
        } else {
            self.properties
                .insert(path.to_owned(), saved.properties.clone());
        }
        let Some(old) = std::sync::Arc::make_mut(&mut self.vault).replace(path, saved) else {
            return;
        };
        self.remap_headings(index, &old.body);
        self.connections.take();
        if self.selected_path().as_deref() == Some(relative) {
            self.editing = false;
        }
        if let Some(location) = self.selected {
            self.refresh(location.note);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::notes::{load, Inspector};
    use std::fs;

    #[test]
    fn saving_refreshes_current_note_and_relinks_the_unchanged_vault(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!("krad-notes-{}", krad_domain::new_uuid()));
        let vault = root.join(VAULT_DIR);
        fs::create_dir_all(vault.join("project"))?;
        fs::write(
            vault.join("project/index.md"),
            "---\naliases: [Home]\n---\n# Index\n[[Guide]]",
        )?;
        fs::write(vault.join("guide.md"), "# Guide\n## Overview")?;
        let loaded = load(&root);
        fs::remove_dir_all(&root)?;
        let mut model = loaded?;
        let relative = Path::new(VAULT_DIR).join("guide.md");
        assert_eq!(model.selected_path(), Some(relative.clone()));
        model.inspector = Inspector::Outline;
        model.reload_saved(
            &relative,
            "---\nsources: [src/lib.rs]\n---\n# Updated\n## New heading\n[[Home]]",
        );
        assert_eq!(model.selected_path(), Some(relative));
        assert_eq!(model.inspector, Inspector::Outline);
        assert_eq!(model.headings[0].text, "Updated");
        assert_eq!(model.headings[1].text, "New heading");
        assert_eq!(model.provenance.sources, ["src/lib.rs"]);
        assert_eq!(model.graph().direct_notes(), [1]);
        model.select(1);
        assert_eq!(
            model.selected_path(),
            Some(Path::new(VAULT_DIR).join("project/index.md"))
        );
        assert_eq!(model.backlinks()[0].from, "guide.md");
        let before = model.selected_path();
        model.reload_saved(&Path::new(VAULT_DIR).join("guide.md"), "# Updated");
        assert_eq!(model.selected_path(), before);
        assert_eq!(model.backlinks().len(), 0);
        Ok(())
    }

    #[test]
    fn saves_outside_the_open_vault_cannot_replace_notes() {
        let mut model = Model::from_notes(vec![("guide.md".into(), Note::parse("# Guide"))]);
        let before = model.vault.clone();
        for path in [
            "guide.md",
            "docs/notes/../guide.md",
            "docs/notes/missing.md",
        ] {
            model.reload_saved(Path::new(path), "# Different");
        }
        assert_eq!(model.vault, before);
    }
}
