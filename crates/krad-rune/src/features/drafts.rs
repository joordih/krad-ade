use crate::{
    features::editor::{
        sheet::{field_key, Shown},
        typing, DraftChange, DraftRevision, FixRefused, QuickFix,
    },
    runtime::bridge::Bridge,
    ui::tokens::{ink, label, DIM, FG, RAISED, SOFT},
    ui::Load,
    State,
};
use rune::{col, el, row, text_input, El, TextEdit, TextStyle, Tx};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::mpsc::{channel, Sender},
};

const LIMIT: u64 = 2 * 1024 * 1024;
const FAILED: u32 = 0xf1_7471;
const CRLF: &str = "\r\n";
const LF: &str = "\n";

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) struct Key {
    pub(crate) host: krad_domain::Host,
    pub(crate) environment: String,
    pub(crate) root: PathBuf,
    pub(crate) relative: PathBuf,
}

pub(crate) struct Save {
    pub(crate) key: Key,
    pub(crate) original: String,
    pub(crate) text: String,
    pub(crate) reply: Sender<Result<(), String>>,
}

pub(crate) struct Document<'a> {
    pub(crate) edit: &'a TextEdit,
    pub(crate) lines: Shown,
}

struct Buffer {
    original: String,
    saved: String,
    sent: String,
    fresh: Load<String>,
    edit: TextEdit,
    saving: Load<()>,
    shared: String,
    revision: DraftRevision,
    touched: bool,
}
impl Buffer {
    fn new(original: String) -> Self {
        let shared = original.replace("\r\n", "\n");
        let edit = TextEdit::new(shared.clone());
        Self {
            original,
            saved: shared.clone(),
            sent: String::new(),
            fresh: Load::Idle,
            edit,
            saving: Load::Idle,
            shared,
            revision: DraftRevision::default(),
            touched: false,
        }
    }
    fn is_changed(&self) -> bool {
        self.edit.text != self.saved || matches!(self.saving, Load::Pending(_) | Load::Failed(_))
    }
    fn settle(&mut self) {
        self.original = std::mem::take(&mut self.sent);
        self.saved = self.original.replace(CRLF, LF);
        self.saving = Load::Idle;
    }
    fn restore(&mut self) {
        let caret = self.edit.focus;
        self.edit.replace_text_recorded(self.saved.clone());
        self.edit.set_caret(caret);
        self.shared.clone_from(&self.saved);
        self.saving = Load::Idle;
    }
    fn reread(&mut self, tx: &mut Tx) -> bool {
        if !self.fresh.poll(tx) {
            return false;
        }
        let Load::Ready(text) = std::mem::take(&mut self.fresh) else {
            return false;
        };
        if self.is_changed() || text == self.original {
            return false;
        }
        let caret = self.edit.focus;
        self.saved = text.replace(CRLF, LF);
        self.shared.clone_from(&self.saved);
        self.original = text;
        self.edit.replace_text(self.saved.clone());
        self.edit.set_caret(caret);
        true
    }
    fn share(&mut self, key: &Key) -> Option<DraftChange> {
        if !std::mem::take(&mut self.touched) || self.edit.text == self.shared {
            return None;
        }
        self.edit.text.clone_into(&mut self.shared);
        self.revision = self.revision.next();
        Some(self.snapshot(key))
    }
    fn snapshot(&self, key: &Key) -> DraftChange {
        DraftChange::Edited {
            root: key.root.clone(),
            relative: key.relative.clone(),
            revision: self.revision,
            text: self.text(),
        }
    }
    fn fix(&mut self, fix: &QuickFix) -> Result<(), FixRefused> {
        if matches!(self.saving, Load::Pending(_)) {
            return Err(FixRefused::ReadOnly);
        }
        if self.edit.text != self.shared {
            return Err(FixRefused::Stale);
        }
        let fixed = fix.apply(&self.text())?;
        self.edit.replace_text_recorded(fixed.replace(CRLF, LF));
        self.touched = true;
        Ok(())
    }
    fn text(&self) -> String {
        if self.original.contains("\r\n") && !self.original.replace("\r\n", "").contains('\n') {
            self.edit.text.replace('\n', "\r\n")
        } else {
            self.edit.text.clone()
        }
    }
}
#[derive(Default)]
pub(crate) struct Model {
    host: krad_domain::Host,
    link: krad_host::HostLink,
    project: Option<(String, PathBuf)>,
    connected: bool,
    open: HashMap<Key, Load<Buffer>>,
    documents: HashSet<Key>,
    shown: RefCell<HashMap<Key, Shown>>,
    sink: Option<Sender<DraftChange>>,
}

fn tell(sink: Option<&Sender<DraftChange>>, change: DraftChange) -> bool {
    sink.is_some_and(|sink| sink.send(change).is_ok())
}

fn read(key: &Key, link: &krad_host::HostLink) -> Result<String, String> {
    if key.host.is_local() != link.is_local() {
        return Err("Workspace changed".into());
    }
    let path = crate::runtime::files::checked_file(link, &key.root, &key.relative)?;
    let bytes = link
        .read_range(&path, 0, LIMIT + 1)
        .map_err(|error| error.to_string())?;
    let text = String::from_utf8(bytes).map_err(|error| error.to_string())?;
    if text.len() as u64 > LIMIT || text.contains('\0') {
        return Err("Only text files up to 2 MiB can be edited".into());
    }
    if text.contains("\r\n") && text.replace("\r\n", "").contains('\n') {
        return Err("Mixed line endings. Normalize the file before editing.".into());
    }
    Ok(text)
}

fn action(title: &'static str) -> El {
    row()
        .key(title)
        .label(title)
        .role("button")
        .focusable(true)
        .center()
        .h(28.)
        .px(10.)
        .radius(6.)
        .hover_fill(ink(RAISED))
        .child(label(title, 13., FG))
}

impl Model {
    pub(crate) fn has_workspace_edits(&self, environment: &str) -> bool {
        self.drafts().any(|k| k.environment == environment)
    }

    pub(crate) fn has_open_edits(&self, environment: &str, root: &Path) -> bool {
        self.drafts()
            .any(|k| k.environment == environment && k.root == root)
    }

    fn drafts(&self) -> impl Iterator<Item = &Key> {
        self.open.keys().filter(|key| self.is_draft(key))
    }

    fn is_draft(&self, key: &Key) -> bool {
        let document = self.documents.contains(key);
        match self.open.get(key) {
            Some(Load::Ready(buffer)) => !document || buffer.is_changed(),
            Some(_) => !document,
            None => false,
        }
    }

    pub(crate) fn is_in(&self, root: &Path) -> bool {
        self.project.as_ref().is_some_and(|(_, open)| open == root)
    }

    pub(crate) fn show(&mut self, path: &Path) {
        let Some(key) = self.key(path).filter(|_| self.connected) else {
            return;
        };
        if !self.open.contains_key(&key) {
            self.documents.insert(key.clone());
            self.open(key);
        }
    }

    pub(crate) fn refresh(&mut self, path: &Path) {
        let Some(key) = self
            .key(path)
            .filter(|key| self.connected && self.documents.contains(key))
        else {
            return;
        };
        match self.open.get_mut(&key) {
            Some(Load::Ready(buffer)) if !buffer.is_changed() => {
                let link = self.link.clone();
                buffer.fresh.start(move || read(&key, &link));
            }
            Some(Load::Failed(_)) => {
                self.open.remove(&key);
                self.open(key);
            }
            _ => {}
        }
    }

    pub(crate) fn keep(&mut self, wanted: impl Fn(&Path) -> bool) {
        let closed: Vec<Key> = self
            .documents
            .iter()
            .filter(|key| !(self.is_draft(key) || self.is_active(key) && wanted(&key.relative)))
            .cloned()
            .collect();
        for key in closed {
            self.documents.remove(&key);
            self.discard(&key);
        }
    }

    fn is_active(&self, key: &Key) -> bool {
        self.host == key.host
            && self
                .project
                .as_ref()
                .is_some_and(|(env, root)| *env == key.environment && *root == key.root)
    }

    pub(crate) fn scope(&mut self, project: Option<(String, PathBuf)>, connected: bool) {
        self.bind_project(
            project,
            connected,
            krad_domain::Host::Local,
            krad_host::HostLink::Local,
        );
    }

    pub(crate) fn remote_scope(
        &mut self,
        project: &crate::runtime::bridge::files::Project,
        link: &krad_host::HostLink,
    ) {
        self.bind_project(
            Some((project.environment.clone(), project.root.clone())),
            !link.is_local(),
            project.host.clone(),
            link.clone(),
        );
    }

    fn bind_project(
        &mut self,
        project: Option<(String, PathBuf)>,
        connected: bool,
        host: krad_domain::Host,
        link: krad_host::HostLink,
    ) {
        if self.project != project || !connected || self.host != host {
            self.sink = None;
        }
        self.host = host;
        self.link = link;
        self.project = project;
        self.connected = connected;
    }
    pub(crate) fn bind_editor(&mut self, sink: Option<Sender<DraftChange>>) {
        self.sink = sink;
        let (Some(sink), Some((environment, root))) = (&self.sink, &self.project) else {
            return;
        };
        for (key, load) in &self.open {
            if self.host != key.host || &key.environment != environment || &key.root != root {
                continue;
            }
            if let Load::Ready(buffer) = load {
                if buffer.revision != DraftRevision::default() && self.is_draft(key) {
                    let _ = sink.send(buffer.snapshot(key));
                }
            }
        }
    }
    fn key(&self, relative: &Path) -> Option<Key> {
        let (environment, root) = self.project.as_ref()?;
        Some(Key {
            host: self.host.clone(),
            environment: environment.clone(),
            root: root.clone(),
            relative: relative.to_owned(),
        })
    }
    pub(crate) fn edit(&mut self, path: &Path) {
        if let Some(key) = self.key(path) {
            self.documents.remove(&key);
            self.open(key);
        }
    }
    pub(crate) fn can_edit(&self, path: &Path) -> bool {
        self.key(path)
            .is_some_and(|key| self.connected || self.open.contains_key(&key))
    }
    fn open(&mut self, key: Key) {
        if self.connected && !self.open.contains_key(&key) {
            let link = self.link.clone();
            self.open
                .entry(key.clone())
                .or_default()
                .start(move || read(&key, &link).map(Buffer::new));
        }
    }
    pub(crate) fn poll(&mut self, tx: &mut Tx, mut reload: impl FnMut(&Path, &str)) -> bool {
        let mut changed = false;
        let mut told = false;
        let sink = self.sink.as_ref();
        self.open.retain(|key, load| {
            changed |= load.poll(tx);
            let Load::Ready(buffer) = load else {
                return true;
            };
            let active = self.project.as_ref().is_some_and(|(env, root)| {
                *env == key.environment && *root == key.root && self.host == key.host
            });
            if buffer.saving.poll(tx) {
                changed = true;
                if matches!(buffer.saving, Load::Ready(())) {
                    let text = if self.documents.contains(key) {
                        buffer.sent.clone()
                    } else {
                        buffer.text()
                    };
                    if active {
                        reload(&key.relative, &text);
                    }
                    told |= tell(
                        sink.filter(|_| active),
                        DraftChange::Saved {
                            root: key.root.clone(),
                            relative: key.relative.clone(),
                            text,
                        },
                    );
                    if !self.documents.contains(key) {
                        return false;
                    }
                    buffer.settle();
                    buffer.touched = true;
                    buffer.shared.clone_from(&buffer.saved);
                }
            }
            if buffer.reread(tx) {
                changed = true;
                told |= tell(
                    sink.filter(|_| active),
                    DraftChange::Saved {
                        root: key.root.clone(),
                        relative: key.relative.clone(),
                        text: buffer.original.clone(),
                    },
                );
            }
            if let Some(change) = buffer.share(key) {
                told |= tell(sink.filter(|_| active), change);
            }
            true
        });
        self.shown
            .get_mut()
            .retain(|key, _| self.open.contains_key(key));
        if told {
            tx.request_poll();
        }
        changed
    }
    fn discard(&mut self, key: &Key) {
        let (dropped, stale) = match self.open.get_mut(key) {
            Some(Load::Ready(buffer)) if self.documents.contains(key) => {
                let stale = matches!(buffer.saving, Load::Failed(_));
                buffer.restore();
                (true, stale)
            }
            Some(_) => (self.open.remove(key).is_some(), false),
            None => (false, false),
        };
        if dropped && self.key(&key.relative).as_ref() == Some(key) {
            tell(
                self.sink.as_ref(),
                DraftChange::Dropped {
                    root: key.root.clone(),
                    relative: key.relative.clone(),
                },
            );
            if stale {
                self.refresh(&key.relative);
            }
        }
    }
    pub(crate) fn apply_fix(&mut self, fix: &QuickFix) -> Result<(), FixRefused> {
        let key = self
            .key(&fix.relative)
            .filter(|key| key.root == fix.root)
            .ok_or(FixRefused::Unavailable)?;
        if !self.connected {
            return Err(FixRefused::ReadOnly);
        }
        match self.open.get_mut(&key) {
            Some(Load::Ready(buffer)) => {
                let fixed = buffer.fix(fix);
                self.documents.insert(key);
                fixed
            }
            Some(Load::Failed(_)) => Err(FixRefused::Unavailable),
            Some(Load::Idle | Load::Pending(_)) => Err(FixRefused::Opening),
            None => {
                self.open(key);
                Err(FixRefused::Opening)
            }
        }
    }
    pub(crate) fn save(&mut self, path: &Path, bridge: &Bridge) -> bool {
        let Some(key) = self.key(path) else {
            return false;
        };
        let document = self.documents.contains(&key);
        let Some(Load::Ready(buffer)) = self.open.get_mut(&key) else {
            return false;
        };
        if document && !buffer.is_changed() {
            return true;
        }
        if !self.connected || matches!(buffer.saving, Load::Pending(_)) {
            return false;
        }
        let (reply, receiver) = channel();
        buffer.fresh = Load::Idle;
        buffer.sent = buffer.text();
        let job = Save {
            key,
            original: buffer.original.clone(),
            text: buffer.sent.clone(),
            reply,
        };
        buffer.saving = if bridge.save(job) {
            Load::Pending(receiver)
        } else {
            Load::Failed("Runtime disconnected. Your draft is still open.".into())
        };
        true
    }
    pub(crate) fn button(&self, path: &Path) -> El {
        let Some(key) = self.key(path) else {
            return label("Read only", 13., DIM);
        };
        let Some(load) = self.open.get(&key) else {
            return if self.can_edit(path) {
                el()
            } else {
                label("Read only", 13., DIM)
            };
        };
        if self.documents.contains(&key) {
            match load {
                Load::Failed(reason) => {
                    return label("Read only", 13., DIM)
                        .help(reason.clone())
                        .key("document-read-only");
                }
                Load::Ready(buffer) if buffer.is_changed() => {}
                _ => return el(),
            }
        }
        if matches!(
            load,
            Load::Ready(Buffer {
                saving: Load::Pending(_),
                ..
            })
        ) {
            return label("Saving…", 13., SOFT);
        }
        let discard = key.clone();
        let mut actions =
            row()
                .gap(4.)
                .center_y()
                .child(action("Discard").on_press(move |s: &mut State| {
                    s.home.drafts.discard(&discard);
                }));
        if matches!(load, Load::Ready(_)) && self.connected {
            actions = actions.child(action("Save").on_press(move |s: &mut State| {
                if s.home.drafts.key(&key.relative).as_ref() == Some(&key) {
                    s.home.drafts.save(&key.relative, &s.home.bridge);
                }
            }));
        }
        actions
    }
    pub(crate) fn opening(&self, path: &Path) -> bool {
        self.key(path)
            .is_some_and(|key| matches!(self.open.get(&key), Some(Load::Pending(_))))
    }

    pub(crate) fn project_root(&self) -> Option<&Path> {
        self.project.as_ref().map(|(_, root)| root.as_path())
    }

    pub(crate) fn cursor(&self, path: &Path) -> Option<(&TextEdit, DraftRevision)> {
        let Load::Ready(buffer) = self.open.get(&self.key(path)?)? else {
            return None;
        };
        Some((&buffer.edit, buffer.revision))
    }

    pub(crate) fn select_match(&mut self, path: &Path, range: std::ops::Range<usize>) {
        let Some(key) = self.key(path) else { return };
        if let Some(Load::Ready(buffer)) = self.open.get_mut(&key) {
            buffer.edit.set_selection(range.start, range.end);
        }
    }

    pub(crate) fn move_cursor(
        &mut self,
        path: &Path,
        line: usize,
        column: usize,
        tx: &mut Tx,
    ) -> bool {
        let Some(key) = self.key(path) else {
            return false;
        };
        let Some(Load::Ready(buffer)) = self.open.get_mut(&key) else {
            return false;
        };
        if let Some(shown) = self.shown.get_mut().get(&key) {
            shown.pane.forget();
        }
        let edit = &mut buffer.edit;
        let range = edit.line_range(line);
        let offset = edit.text[range.clone()]
            .char_indices()
            .nth(column)
            .map_or(range.end, |(byte, _)| range.start + byte);
        edit.set_selection(offset, offset);
        tx.focus(field_key(path), false);
        true
    }

    pub(crate) fn has_draft(&self, path: &Path) -> bool {
        self.key(path).is_some_and(|key| self.is_draft(&key))
    }

    pub(crate) fn is_open(&self, path: &Path) -> bool {
        self.key(path)
            .is_some_and(|key| self.open.contains_key(&key))
    }

    pub(crate) fn document(&self, path: &Path) -> Option<Document<'_>> {
        let key = self.key(path)?;
        let Load::Ready(buffer) = self.open.get(&key)? else {
            return None;
        };
        let mut shown = self.shown.borrow_mut();
        let lines = shown
            .entry(key)
            .or_insert_with(|| Shown::new(path, &buffer.edit));
        lines.follow(path, &buffer.edit);
        Some(Document {
            edit: &buffer.edit,
            lines: lines.clone(),
        })
    }

    pub(crate) fn waiting(&self, path: &Path) -> Option<El> {
        let key = self.key(path).filter(|key| self.is_draft(key))?;
        match self.open.get(&key)? {
            Load::Ready(_) => None,
            Load::Failed(message) => Some(label(message, 14., FAILED).wrap().padding(16.)),
            _ => Some(label("Opening…", 14., DIM).padding(16.)),
        }
    }

    pub(crate) fn editor(&self, path: &Path) -> Option<El> {
        if let Some(waiting) = self.waiting(path) {
            return Some(waiting);
        }
        self.open.get(&self.key(path)?)?;
        let viewport = col()
            .key(format!("draft-scroll-{}", path.display()))
            .grow(1.)
            .min_h(0.)
            .w_full()
            .scroll(rune::ScrollSpec::default())
            .children(
                self.field(path, TextStyle::new(14., 400.).lh(22.))
                    .map(rune::El::w_full),
            );
        Some(
            col()
                .min_w(0.)
                .min_h(0.)
                .grow(1.)
                .padding(16.)
                .gap(8.)
                .children(self.notice(path))
                .child(viewport),
        )
    }

    pub(crate) fn notice(&self, path: &Path) -> Vec<El> {
        let Some(Load::Ready(buffer)) = self.key(path).and_then(|key| self.open.get(&key)) else {
            return Vec::new();
        };
        let mut notes = Vec::new();
        if let Load::Failed(error) = &buffer.saving {
            notes.push(
                label(error, 13., FAILED)
                    .key(format!("draft-save-error-{}", path.display()))
                    .role("alert")
                    .wrap()
                    .selectable(true),
            );
        }
        if !self.connected {
            notes.push(label("Read only · Draft retained", 13., SOFT));
        }
        notes
    }

    fn write_key(&mut self, path: &Path, event: &rune::KeyEvent) -> bool {
        let Some(key) = self.key(path).filter(|_| self.connected) else {
            return false;
        };
        let Some(Load::Ready(buffer)) = self.open.get_mut(&key) else {
            return false;
        };
        if matches!(buffer.saving, Load::Pending(_)) && !self.documents.contains(&key) {
            return false;
        }
        let handled = typing::key(&mut buffer.edit, event);
        buffer.touched |= handled;
        handled
    }

    pub(crate) fn code_field(&self, path: &Path, style: TextStyle) -> Option<El> {
        let field = self.field(path, style)?;
        let relative = path.to_owned();
        Some(
            field
                .line_home_end(true)
                .autocorrect(false)
                .smart_quotes(false)
                .smart_dashes(false)
                .smart_period(false)
                .text_replacement(false)
                .on_input_key(move |s: &mut State, event: &rune::KeyEvent, tx: &mut Tx| {
                    if event.is_command('s') {
                        return s.home.drafts.save(&relative, &s.home.bridge);
                    }
                    find_key(s, event, tx) || s.home.drafts.write_key(&relative, event)
                }),
        )
    }

    fn field(&self, path: &Path, style: TextStyle) -> Option<El> {
        let key = self.key(path)?;
        let Load::Ready(buffer) = self.open.get(&key)? else {
            return None;
        };
        let waiting = matches!(buffer.saving, Load::Pending(_)) && !self.documents.contains(&key);
        let field = text_input(&buffer.edit, style)
            .key(field_key(&key.relative))
            .label("Edit text")
            .reveal_caret_on_focus(true)
            .on_input_key(find_key)
            .return_inserts_newline(true)
            .read_only(!self.connected || waiting)
            .color(ink(FG))
            .grow(1.)
            .on_edit_opt(move |s: &mut State| {
                let drafts = &mut s.home.drafts;
                match drafts.open.get_mut(&key)? {
                    Load::Ready(buffer) => {
                        buffer.touched = true;
                        Some(&mut buffer.edit)
                    }
                    _ => None,
                }
            });
        Some(field)
    }
}

fn find_key(s: &mut State, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
    let plain = !event.mods.cmd && !event.mods.ctrl && !event.mods.alt;
    if event.key == rune::Key::Enter && plain && s.home.editor.selected_hit(&s.home.drafts) {
        s.home
            .editor
            .advance_find(&mut s.home.drafts, event.mods.shift, tx);
        return true;
    }
    false
}

#[cfg(test)]
#[path = "../../tests/flows/drafts.rs"]
mod tests;
