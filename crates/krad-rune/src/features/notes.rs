mod editing;
mod images;
mod remote;
pub(crate) use remote::load_remote;
mod inspector;
mod markdown;
mod navigation;
mod reader;
#[cfg(test)]
#[path = "../../tests/flows/notes/suite.rs"]
mod tests;
mod transitions;
mod tree;
use navigation::{History, Location};
use transitions::Face;

use crate::{
    ui::widgets::{
        c, dot, font, line, mono, panel, small, space, BODY, FG, INSET, MUTED, SELECTED, SUB,
    },
    State,
};
use krad_domain::{
    outline, relative_age, vault_dir, Backlink, Heading, Note, NoteProvenance, Properties,
    VaultIndex, VaultNote, NOTE_EXTENSION, VAULT_DIR,
};
use rune::{col, el, row, text, tok::Family, El, ScrollSpec};
use std::{
    cell::OnceCell,
    collections::{HashMap, HashSet},
    fs,
    io::{self, Read},
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MAX_NOTE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_VAULT_BYTES: u64 = 64 * 1024 * 1024;
const TREE_WIDTH: f32 = 250.;
const NOTE_ROW: f32 = 28.;
const INDENT: f32 = 16.;
const READING_WIDTH: f32 = 640.;
const EDITOR_WIDTH: f32 = 680.;

#[derive(Default, Debug, PartialEq, Eq, Clone, Copy)]
enum Inspector {
    #[default]
    Backlinks,
    Outline,
    Graph,
}

#[derive(Default, Debug)]
pub(crate) struct Model {
    vault: std::sync::Arc<VaultIndex>,
    properties: HashMap<String, Properties>,
    provenance: NoteProvenance,
    selected: Option<Location>,
    history: History,
    collapsed: HashSet<String>,
    tree: OnceCell<tree::Tree>,
    inspector: Inspector,
    editing: bool,
    headings: Vec<Heading>,
    reader: reader::Reader,
    files: Option<images::Project>,
    title: Option<markdown::Inline>,
    inspector_hidden: bool,
    tree_size: crate::ui::split::Size,
    inspector_size: crate::ui::split::Size,
    backlinks: OnceCell<Vec<Backlink>>,
    connections: OnceCell<inspector::graph::Connections>,
    graph: OnceCell<inspector::Graph>,
}

pub(crate) fn sync_editing(state: &mut State) {
    let active_path = state
        .home
        .notes_mut()
        .filter(|model| model.editing)
        .and_then(|model| model.selected_path());
    let closed = active_path.is_some_and(|path| state.home.drafts.editor(&path).is_none());
    if closed {
        if let Some(model) = state.home.notes_mut() {
            model.editing = false;
        }
    }
}

impl Model {
    pub(crate) fn index(&self) -> &std::sync::Arc<VaultIndex> {
        &self.vault
    }

    pub(crate) fn has_note(&self) -> bool {
        self.selected.is_some()
    }

    pub(crate) fn toggle_inspector(&mut self) -> bool {
        if !self.has_note() {
            return false;
        }
        self.inspector_hidden = !self.inspector_hidden;
        true
    }

    fn tree_width(&self) -> f32 {
        self.tree_size.value(TREE_WIDTH, 200., 440.)
    }
    fn inspector_width(&self) -> f32 {
        self.inspector_size
            .value(inspector::INSPECTOR_WIDTH, 288., 520.)
    }

    pub(crate) fn minimum_width(&self) -> f32 {
        const DOCUMENT_MIN: f32 = 344.;
        self.tree_width()
            + DOCUMENT_MIN
            + crate::ui::GUTTER
            + if self.inspector_hidden || !self.has_note() {
                0.
            } else {
                self.inspector_width() + crate::ui::GUTTER
            }
    }

    fn backlinks(&self) -> &[Backlink] {
        self.backlinks.get_or_init(|| {
            self.selected
                .and_then(|loc| self.vault.notes().get(loc.note))
                .map_or_else(Vec::new, |note| self.vault.backlinks(&note.path))
        })
    }

    fn show(&mut self, location: Location) {
        let position = location.note;
        let same_note = self.selected.is_some_and(|old| old.note == position);
        self.selected = Some(location);
        if same_note {
            return;
        }
        self.refresh(position);
    }

    fn refresh(&mut self, position: usize) {
        let Some(note) = self.vault.notes().get(position) else {
            return;
        };
        self.provenance =
            self.properties
                .get(&note.path)
                .map_or_else(NoteProvenance::default, |props| {
                    Note {
                        properties: props.clone(),
                        body: String::new(),
                    }
                    .provenance()
                });
        self.headings = outline(&note.body);
        let mut title = markdown::Inline::parse(&note.title);
        title.bind(self);
        self.title = Some(title);
        self.reader = reader::Reader::new(note, &self.headings);
        self.backlinks.take();
        self.graph.take();
        for folder in Path::new(&note.path).ancestors().skip(1) {
            if let Some(name) = folder.to_str() {
                if self.collapsed.remove(name) {
                    self.tree.take();
                }
            }
        }
    }
}

fn collect(
    dir: &Path,
    prefix: &str,
    notes: &mut Vec<(String, Note)>,
    remaining: &mut u64,
    visible: &std::sync::Weak<()>,
) -> io::Result<()> {
    check_visible(visible)?;
    for entry in fs::read_dir(dir)? {
        check_visible(visible)?;
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let kind = entry.file_type()?;
        let file = entry.path();
        let path = format!("{prefix}{name}");
        if kind.is_dir() {
            collect(&file, &format!("{path}/"), notes, remaining, visible)?;
        } else if kind.is_file()
            && file
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case(NOTE_EXTENSION))
        {
            let mut body = String::new();
            let bytes = fs::File::open(&file)?
                .take(MAX_NOTE_BYTES.min(*remaining) + 1)
                .read_to_string(&mut body)?;
            let bytes = u64::try_from(bytes).map_err(io::Error::other)?;
            if bytes > MAX_NOTE_BYTES {
                return Err(io::Error::other(format!(
                    "{path} exceeds the 2 MiB note limit"
                )));
            }
            *remaining = remaining
                .checked_sub(bytes)
                .ok_or_else(|| io::Error::other("Vault exceeds the 64 MiB limit"))?;
            check_visible(visible)?;
            notes.push((path, Note::parse(&body)));
        }
    }
    Ok(())
}

fn check_visible(visible: &std::sync::Weak<()>) -> io::Result<()> {
    if visible.strong_count() == 0 {
        return Err(io::Error::other("Notes closed"));
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn load(root: &Path) -> Result<Model, String> {
    let owner = std::sync::Arc::new(());
    load_visible(root, &std::sync::Arc::downgrade(&owner))
}

pub(crate) fn load_visible(root: &Path, visible: &std::sync::Weak<()>) -> Result<Model, String> {
    check_visible(visible).map_err(|error| error.to_string())?;

    let dir = vault_dir(root);
    let vault = match dir.canonicalize() {
        Ok(vault) => vault,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Model::default()),
        Err(error) => return Err(format!("Cannot open {VAULT_DIR}: {error}")),
    };
    if !vault.starts_with(root.canonicalize().map_err(|error| error.to_string())?) {
        return Err(format!("{VAULT_DIR} points outside this project"));
    }
    let mut notes = Vec::new();
    let mut remaining = MAX_VAULT_BYTES;
    collect(&vault, "", &mut notes, &mut remaining, visible)
        .map_err(|error| format!("Cannot read {VAULT_DIR}: {error}"))?;
    check_visible(visible).map_err(|error| error.to_string())?;
    Ok(Model::from_notes(notes).with_images(root, krad_host::HostLink::Local))
}

fn caption(value: &str, size: f32, ink: u32) -> El {
    text(value.to_owned()).font(font(size, 400.)).color(c(ink))
}

fn scroll() -> El {
    col().grow(1.).min_h(0.).scroll(ScrollSpec::default())
}

fn open(item: El, position: usize) -> El {
    item.focusable(true)
        .hover_fill(crate::ui::theme::wash().alpha(0.06))
        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
            sync_editing(s);
            if let Some(model) = s.home.notes_mut() {
                model.select(position);
                model.reveal(tx);
            }
        })
}

fn provenance_segments(provenance: &NoteProvenance, now: SystemTime) -> Vec<String> {
    let mut parts = Vec::new();
    match (&provenance.generated_by, &provenance.model) {
        (Some(harness), Some(model)) => parts.push(format!("Written by {harness} · {model}")),
        (Some(harness), None) => parts.push(format!("Written by {harness}")),
        (None, Some(model)) => parts.push(format!("Written with {model}")),
        (None, None) => {}
    }
    if !provenance.sources.is_empty() {
        let count = provenance.sources.len();
        let noun = if count == 1 { "source" } else { "sources" };
        let prefix = if parts.is_empty() { "From" } else { "from" };
        parts.push(format!("{prefix} {count} {noun}"));
    }
    if let Some(seconds) = provenance.generated_at {
        let at = UNIX_EPOCH + Duration::from_secs(seconds);
        let age = now.duration_since(at).unwrap_or_default();
        let rel = relative_age(age);
        parts.push(if rel == "now" {
            "generated just now".to_owned()
        } else {
            format!("generated {rel} ago")
        });
    }
    parts
}

fn provenance_subtitle(provenance: &NoteProvenance) -> Option<El> {
    let parts = provenance_segments(provenance, SystemTime::now());
    if parts.is_empty() {
        return None;
    }
    let mut bar = row().key("note-provenance").gap(10.).center_y();
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            bar = bar.child(caption("·", 13., MUTED));
        }
        bar = bar.child(caption(part, 13., MUTED));
    }
    Some(bar)
}

fn document(
    note: &VaultNote,
    model: &Model,
    edits: &crate::features::drafts::Model,
    reduced: bool,
) -> El {
    let relative = Path::new(VAULT_DIR).join(&note.path);
    let editor = model.editing.then(|| edits.editor(&relative)).flatten();
    let header = editing::header(model, note, edits, &relative, editor.is_some());
    let body = panel().grow(1.).min_w(0.).shrink().child(header);
    if let Some(editor) = editor {
        return body.child(transitions::face(
            Face::Edit,
            reduced,
            col()
                .key("note-editor")
                .grow(1.)
                .min_h(0.)
                .items_center()
                .px(24.)
                .py(12.)
                .child(
                    col()
                        .w_full()
                        .max_w(EDITOR_WIDTH)
                        .grow(1.)
                        .min_h(0.)
                        .radius(8.)
                        .fill(c(INSET))
                        .border(1., crate::ui::theme::wash().alpha(0.06))
                        .font(font(13., 400.).family(Family::Mono).lh(22.))
                        .child(editor),
                ),
        ));
    }
    let mut reader = col().w_full().max_w(READING_WIDTH).mt(12.).pb(40.).gap(14.);
    if let Some(title) = &model.title {
        reader = reader.child(title.render(24., 600., 32., FG).key(navigation::TITLE));
    }
    if let Some(subtitle) = provenance_subtitle(&model.provenance) {
        reader = reader.child(subtitle);
    }
    reader = reader.children(model.reader.rows());
    body.child(transitions::face(
        Face::Read,
        reduced,
        scroll()
            .px(24.)
            .key(navigation::reader_key(&note.path))
            .items_center()
            .child(reader),
    ))
}

impl Model {
    pub(crate) fn edited_docs(&self) -> impl Iterator<Item = String> + '_ {
        self.vault
            .notes()
            .iter()
            .filter(|n| n.generated && n.edited)
            .map(|n| format!("{VAULT_DIR}/{}", n.path))
    }
}

pub(crate) fn view(
    model: &Model,
    edits: &crate::features::drafts::Model,
    reduced: bool,
    tools: El,
) -> El {
    let body = row()
        .grow(1.)
        .min_w(0.)
        .shrink()
        .h_full()
        .child(tree::view(model, tools).key("vault-tree"))
        .child(crate::ui::split::optional(
            "Resize notes tree",
            crate::ui::split::Axis::Left,
            model.tree_width(),
            200.,
            440.,
            |s| s.home.notes_mut().map(|m| &mut m.tree_size),
        ));
    let Some(note) = model.selected.and_then(|i| model.vault.notes().get(i.note)) else {
        return body.child(
            panel()
                .grow(1.)
                .center()
                .child(small("No Markdown notes in docs/notes")),
        );
    };
    let body = body.child(document(note, model, edits, reduced).key("note-document"));
    if model.inspector_hidden {
        body
    } else {
        body.child(crate::ui::split::optional(
            "Resize inspector",
            crate::ui::split::Axis::Right,
            model.inspector_width(),
            288.,
            520.,
            |s| s.home.notes_mut().map(|m| &mut m.inspector_size),
        ))
        .child(inspector::view(model, note, reduced))
    }
}
