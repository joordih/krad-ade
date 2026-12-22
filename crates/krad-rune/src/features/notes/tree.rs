use super::{
    c, caption, col, dot, el, mono, open, panel, row, scroll, small, space, El, Model, State, BODY,
    FG, INDENT, MUTED, NOTE_ROW, SELECTED, SUB, VAULT_DIR,
};
use std::collections::{hash_map::DefaultHasher, HashMap, HashSet};
use std::hash::{Hash, Hasher};

pub(super) const SCROLL: &str = "vault-scroll";

#[derive(Debug)]
struct Entry {
    path: String,
    note: Option<usize>,
    inset: f32,
}

#[derive(Debug)]
pub(super) struct Tree {
    rows: Vec<Entry>,
    positions: HashMap<usize, usize>,
    version: u64,
}

impl Tree {
    fn new(model: &Model) -> Self {
        let mut rows = Vec::new();
        let mut shown = HashSet::new();
        let mut positions = HashMap::new();
        let mut hash = DefaultHasher::new();
        'notes: for (i, note) in model.vault.notes().iter().enumerate() {
            let mut inset = 8.;
            for (end, _) in note.path.match_indices('/') {
                let folder = &note.path[..end];
                if shown.insert(folder) {
                    folder.hash(&mut hash);
                    rows.push(Entry {
                        path: folder.to_owned(),
                        note: None,
                        inset,
                    });
                }
                if model.collapsed.contains(folder) {
                    continue 'notes;
                }
                inset += INDENT;
            }
            note.path.hash(&mut hash);
            positions.insert(i, rows.len());
            rows.push(Entry {
                path: note.path.clone(),
                note: Some(i),
                inset,
            });
        }
        Self {
            rows,
            positions,
            version: hash.finish(),
        }
    }
}

impl Model {
    fn tree(&self) -> &Tree {
        self.tree.get_or_init(|| Tree::new(self))
    }
}

impl Entry {
    fn folder(&self, model: &Model) -> El {
        let key = self.path.clone();
        let name = self.path.rsplit('/').next().unwrap_or(&self.path);
        let collapsed = model.collapsed.contains(&key);
        let inset = self.inset;
        row()
            .key(key.clone())
            .pl(inset)
            .h(NOTE_ROW)
            .gap(8.)
            .center_y()
            .focusable(true)
            .hover_fill(crate::ui::theme::wash().alpha(0.06))
            .radius(6.)
            .on_press(move |s: &mut State| {
                if let Some(model) = s.home.notes_mut() {
                    model.tree.take();
                    if !model.collapsed.remove(&key) {
                        model.collapsed.insert(key.clone());
                    }
                }
            })
            .child(small(if collapsed { "▸" } else { "▾" }))
            .child(caption(name, 13., BODY).min_w(0.).shrink().truncate())
    }

    fn view(&self, model: &Model) -> El {
        let Some(i) = self.note else {
            return self.folder(model);
        };
        let note = &model.vault.notes()[i];
        let active = model.selected.is_some_and(|location| location.note == i);
        let inset = self.inset;
        let mut item = row()
            .key(note.path.clone())
            .pl(inset + 8.)
            .pr(8.)
            .h(NOTE_ROW)
            .radius(6.)
            .center_y()
            .child(
                caption(&note.title, 13., if active { FG } else { SUB })
                    .min_w(0.)
                    .shrink()
                    .truncate(),
            )
            .child(space());
        if note.generated {
            item = item.child(dot(MUTED));
        }
        open(item, i)
    }
}

fn entry(state: &State, index: usize) -> Option<(&Model, &Entry)> {
    let model = state.home.notes()?;
    Some((model, model.tree().rows.get(index)?))
}

pub(super) fn view(model: &Model, tools: El) -> El {
    let tree = model.tree();
    let rows = col()
        .key("vault-rows")
        .w_full()
        .growth(rune::GrowthSpec::default())
        .virtual_rows_version(tree.version)
        .virtual_rows(
            tree.rows.len(),
            NOTE_ROW,
            |s: &State, i| {
                entry(s, i)
                    .map_or_else(|| format!("missing-note-{i}"), |(_, e)| e.path.clone())
                    .into()
            },
            |s: &State, i| entry(s, i).map_or_else(el, |(m, e)| e.view(m)),
        );
    let mut inner = col();
    if let Some(row_index) = model.selected.and_then(|loc| tree.positions.get(&loc.note)) {
        #[expect(
            clippy::cast_precision_loss,
            reason = "Rune lays out rows in f32 pixels"
        )]
        let offset = NOTE_ROW * *row_index as f32;
        inner = inner.child(
            el().key("note-highlight")
                .absolute(0., offset)
                .w_full()
                .h(NOTE_ROW)
                .radius(6.)
                .fill(c(SELECTED))
                .frame_motion(crate::ui::motion::SNAP),
        );
    }
    panel()
        .w(model.tree_width())
        .padding(8.)
        .child(
            row()
                .h(32.)
                .px(8.)
                .center_y()
                .child(caption("Vault", 13., SUB))
                .child(space())
                .child(mono(VAULT_DIR, 12., MUTED)),
        )
        .child(tools)
        .child(scroll().key(SCROLL).child(inner.child(rows)))
}
