use crate::{
    features::editor::{DraftChange, DraftRevision, FixRefused, QuickFix},
    runtime::bridge::Bridge,
    ui::tokens::{ink, label, DIM, FG, RAISED, SOFT},
    ui::Load,
    State,
};
use rune::{col, row, text_input, El, TextEdit, TextStyle, Tx};
use std::{
    collections::HashMap,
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

struct Buffer {
    original: String,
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
            edit,
            saving: Load::Idle,
            shared,
            revision: DraftRevision::default(),
            touched: false,
        }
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
    sink: Option<Sender<DraftChange>>,
}

fn tell(sink: Option<&Sender<DraftChange>>, change: DraftChange) -> bool {
    sink.is_some_and(|sink| sink.send(change).is_ok())
}

fn read(key: &Key, link: &krad_host::HostLink) -> Result<Buffer, String> {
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
    Ok(Buffer::new(text))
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
        self.open.keys().any(|k| k.environment == environment)
    }

    pub(crate) fn has_open_edits(&self, environment: &str, root: &Path) -> bool {
        self.open
            .keys()
            .any(|k| k.environment == environment && k.root == root)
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
                if buffer.revision != DraftRevision::default() {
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
                .start(move || read(&key, &link));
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
                    let text = buffer.text();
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
                    return false;
                }
            }
            if let Some(change) = buffer.share(key) {
                told |= tell(sink.filter(|_| active), change);
            }
            true
        });
        if told {
            tx.request_poll();
        }
        changed
    }
    fn discard(&mut self, key: &Key) {
        if self.open.remove(key).is_some() && self.key(&key.relative).as_ref() == Some(key) {
            tell(
                self.sink.as_ref(),
                DraftChange::Dropped {
                    root: key.root.clone(),
                    relative: key.relative.clone(),
                },
            );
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
            Some(Load::Ready(buffer)) => buffer.fix(fix),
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
        let Some(Load::Ready(buffer)) = self.open.get_mut(&key) else {
            return false;
        };
        if !self.connected || matches!(buffer.saving, Load::Pending(_)) {
            return false;
        }
        let (reply, receiver) = channel();
        let job = Save {
            key,
            original: buffer.original.clone(),
            text: buffer.text(),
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
            if !self.can_edit(path) {
                return label("Read only", 13., DIM);
            }
            return action("Edit").on_press(move |s: &mut State| s.home.drafts.edit(&key.relative));
        };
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
        let edit = &mut buffer.edit;
        let range = edit.line_range(line);
        let offset = edit.text[range.clone()]
            .char_indices()
            .nth(column)
            .map_or(range.end, |(byte, _)| range.start + byte);
        edit.set_selection(offset, offset);
        tx.focus(format!("source-{}", path.display()), false);
        true
    }

    pub(crate) fn has_draft(&self, path: &Path) -> bool {
        self.key(path)
            .is_some_and(|key| self.open.contains_key(&key))
    }

    pub(crate) fn editor(&self, path: &Path) -> Option<El> {
        self.styled_editor(path, TextStyle::new(14., 400.).lh(22.))
    }

    pub(crate) fn styled_editor(&self, path: &Path, style: TextStyle) -> Option<El> {
        let key = self.key(path)?;
        let buffer = match self.open.get(&key)? {
            Load::Ready(value) => value,
            Load::Failed(message) => return Some(label(message, 14., FAILED).wrap().padding(16.)),
            _ => return Some(label("Opening…", 14., DIM).padding(16.)),
        };
        let mut body = col().min_w(0.).min_h(0.).grow(1.).padding(16.).gap(8.);
        if let Load::Failed(error) = &buffer.saving {
            body = body.child(
                label(error, 13., FAILED)
                    .key(format!("draft-save-error-{}", path.display()))
                    .role("alert")
                    .wrap()
                    .selectable(true),
            );
        }
        if !self.connected {
            body = body.child(label("Read only · Draft retained", 13., SOFT));
        }
        let input = text_input(&buffer.edit, style)
            .key(format!("source-{}", key.relative.display()))
            .label("Edit text")
            .reveal_caret_on_focus(true)
            .on_input_key(|s: &mut State, event: &rune::KeyEvent, tx: &mut rune::Tx| {
                if event.key == rune::Key::Enter
                    && !event.mods.cmd
                    && !event.mods.ctrl
                    && !event.mods.alt
                    && s.home.editor.selected_hit(&s.home.drafts)
                {
                    s.home
                        .editor
                        .advance_find(&mut s.home.drafts, event.mods.shift, tx);
                    return true;
                }
                false
            })
            .return_inserts_newline(true)
            .read_only(!self.connected || matches!(buffer.saving, Load::Pending(_)))
            .color(ink(FG))
            .grow(1.)
            .w_full()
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
        let viewport = col()
            .key(format!("draft-scroll-{}", path.display()))
            .grow(1.)
            .min_h(0.)
            .w_full()
            .scroll(rune::ScrollSpec::default())
            .child(input);
        Some(body.child(viewport))
    }
}

#[cfg(test)]
#[path = "../../tests/flows/drafts.rs"]
mod tests;
