mod browse;
mod detail;
mod install;
mod program;
#[cfg(test)]
mod tests;
mod values;

pub(super) use install::Installer;
pub(crate) use program::Ask as ProgramAsk;

use super::{
    card, divider, edit_settings, label, strip, Model, State, EXTENSIONS, INPUT_BORDER, SUB, WHITE,
};
use crate::runtime::extensions::Status;
use crate::ui::plain_text::{plain_text, plain_title};
use crate::ui::widgets::{button, c, font, BAD, MUTED};
use crate::ui::Load;
use krad_domain::{ExtensionEntry, ExtensionSource};
use krad_extensions::Inspected;
use rune::{col, text_input, El, TextEdit, Tx};
use std::{path::Path, sync::Arc};

const PAGE: usize = 6;
const FIELD_HEIGHT: f32 = 36.;

#[derive(Default)]
pub(super) struct Browser {
    page: usize,
    review: Load<Arc<Inspected>>,
    target: Option<usize>,
    owner: Arc<()>,
    is_removing: bool,
    fields: Option<Vec<values::Field>>,
    address: TextEdit,
    search: TextEdit,
    repository: TextEdit,
    repository_problem: Option<String>,
    program: Option<Status>,
    ask: Option<ProgramAsk>,
}

impl Browser {
    fn close_review(&mut self) {
        self.review = Load::Idle;
        self.target = None;
        self.is_removing = false;
        self.fields = None;
        self.program = None;
    }
}

fn inspect(dir: &Path, entry: ExtensionEntry) -> Result<Arc<Inspected>, String> {
    let checked = krad_extensions::inspect(dir, entry)
        .map_err(|error| format!("Cannot inspect this extension: {error}"))?;
    if checked.manifest().is_none() && checked.summary.is_empty() {
        return Err("No extension or language definitions found in this folder.".into());
    }
    Ok(Arc::new(checked))
}

impl Model {
    pub(crate) fn poll_extensions(&mut self, tx: &mut Tx) -> bool {
        self.extensions.review.poll(tx)
    }

    fn extension_results(&self) -> impl Iterator<Item = (usize, &ExtensionEntry)> + Clone {
        let query = self.query.text.trim().to_ascii_lowercase();
        let entries = &self.settings.extensions;
        let filter = !query.is_empty()
            && !self.sections[EXTENSIONS].name.eq_ignore_ascii_case(&query)
            && entries
                .iter()
                .any(|entry| entry.id.as_ref().contains(&query));
        entries
            .iter()
            .enumerate()
            .filter(move |(_, entry)| !filter || entry.id.as_ref().contains(&query))
    }

    fn accepts(&self, checked: &Inspected) -> bool {
        self.editable()
            && self.current_section() == Some(EXTENSIONS)
            && match self.extensions.target {
                Some(i) => self.settings.extensions.get(i) == Some(&checked.entry),
                None => !self
                    .settings
                    .extensions
                    .iter()
                    .any(|e| e.id == checked.entry.id),
            }
    }

    fn approve(&mut self, checked: &Arc<Inspected>) {
        if !matches!(&self.extensions.review, Load::Ready(current) if Arc::ptr_eq(current, checked))
            || !self.accepts(checked)
        {
            return;
        }
        let target = self.extensions.target;
        let mut entry = checked.entry.clone();
        entry.trusted = Some(checked.fingerprint.clone());
        if target.is_none() {
            self.extensions.page = self.settings.extensions.len() / PAGE;
        }
        self.mutate(|s| match target {
            Some(i) => s.extensions[i] = entry,
            None => s.extensions.push(entry),
        });
        self.installer.notice = None;
        self.extensions.close_review();
    }

    fn change_entry(
        &mut self,
        i: usize,
        original: &ExtensionEntry,
        change: fn(&mut ExtensionEntry),
    ) {
        if self.current_section() == Some(EXTENSIONS)
            && self.settings.extensions.get(i) == Some(original)
        {
            self.mutate(|s| change(&mut s.extensions[i]));
        }
    }

    fn review_entry(&mut self, i: usize) {
        let Some(entry) = self.settings.extensions.get(i).cloned() else {
            return;
        };
        let Some(dir) = self.installer.dir.clone() else {
            return;
        };
        self.extensions.close_review();
        self.installer.values.dismiss_secret_note();
        self.extensions.target = Some(i);
        self.extensions.review.start(move || inspect(&dir, entry));
    }
}

fn add_folder(s: &mut State, tx: &mut Tx) {
    let Some(m) = s.home.settings_mut().filter(|m| m.editable()) else {
        return;
    };
    let Some(dir) = m.installer.dir.clone() else {
        return;
    };
    let owner = Arc::clone(&m.extensions.owner);
    tx.open_folder(
        rune::FileDialogOptions {
            title: "Add extension".into(),
            ..Default::default()
        },
        move |s: &mut State, result, _tx: &mut Tx| {
            edit_settings(s, |m| {
                if !m.editable() || !Arc::ptr_eq(&owner, &m.extensions.owner) {
                    return;
                }
                match result {
                    Ok(Some(path)) => {
                        m.extensions.close_review();
                        m.extensions.review.start(move || {
                            let entry = krad_extensions::add_folder(&path)
                                .map_err(|_| "Invalid extension folder.")?;
                            inspect(&dir, entry)
                        });
                    }
                    Ok(None) => {}
                    Err(_) => {
                        m.extensions.review = Load::Failed("Could not open folder picker.".into());
                    }
                }
            });
        },
    );
}

fn action(key: impl Into<String>, title: &'static str) -> El {
    button(title, false)
        .key(key.into())
        .role("button")
        .label(title)
        .focusable(true)
        .press_on_return()
}

fn line_field(
    edit: &TextEdit,
    key: impl Into<String>,
    title: &str,
    placeholder: &str,
    access: impl Fn(&mut State) -> Option<&mut TextEdit> + 'static,
    submit: impl Fn(&mut Model) + 'static,
) -> El {
    strip(0.)
        .h(FIELD_HEIGHT)
        .grow(1.)
        .min_w(0.)
        .px(10.)
        .radius(6.)
        .border(1., crate::ui::theme::overlay(INPUT_BORDER))
        .child(
            text_input(edit, font(13., 400.))
                .key(key.into())
                .label(title.to_owned())
                .single_line()
                .grow(1.)
                .color(c(WHITE))
                .placeholder(placeholder, c(MUTED))
                .on_edit_opt(access)
                .on_submit(move |s: &mut State, _: &mut Tx| edit_settings(s, |m| submit(m))),
        )
}

fn entry_row(m: &Model, i: usize, entry: &ExtensionEntry) -> El {
    let source = match entry.source {
        ExtensionSource::Folder(_) => "Local folder",
        ExtensionSource::Pinned { .. } => "Extension index",
        ExtensionSource::Git(_) => "Git",
    };
    let status = if entry.trusted.is_some() {
        "Fingerprint set"
    } else {
        "Not trusted"
    };
    let mut detail = format!("{source} · {status}");
    if m.installer.listed_update(entry) {
        detail.push_str(" · Update available");
    }
    let toggle = if entry.enabled { "Disable" } else { "Enable" };
    let row = strip(8.).py(12.).child(
        col()
            .grow(1.)
            .min_w(0.)
            .child(label(entry.id.as_ref(), 14., WHITE).truncate())
            .child(label(&detail, 12., SUB).wrap()),
    );
    if !m.editable() {
        return row.child(label(
            if entry.enabled { "Enabled" } else { "Disabled" },
            13.,
            SUB,
        ));
    }
    let original = entry.clone();
    let review = entry.clone();
    row.child(
        action(format!("extension-review-{i}"), "Manage").on_press(move |s: &mut State| {
            edit_settings(s, |m| {
                if m.editable() && m.settings.extensions.get(i) == Some(&review) {
                    m.installer.notice = None;
                    m.review_entry(i);
                }
            });
        }),
    )
    .child(
        action(format!("extension-toggle-{i}"), toggle).on_press(move |s: &mut State| {
            edit_settings(s, |m| {
                m.change_entry(i, &original, |e| e.enabled = !e.enabled);
            });
        }),
    )
}

fn installed(m: &Model) -> El {
    let browser = &m.extensions;
    let mut head = strip(8.).child(label("Registered extensions", 15., WHITE).grow(1.));
    if m.editable() {
        head = head.child(action("extension-add", "Add folder").on_press(add_folder));
    }
    let entries = m.extension_results();
    let count = if m.query.text.trim().is_empty() {
        m.settings.extensions.len()
    } else {
        entries.clone().count()
    };
    let final_page = count.saturating_sub(1) / PAGE;
    let page = browser.page.min(final_page);
    for (next, title) in [
        (page.checked_sub(1), "Previous"),
        ((page < final_page).then_some(page + 1), "Next"),
    ] {
        if let Some(n) = next {
            head = head.child(
                action(format!("extensions-{title}"), title)
                    .on_press(move |s: &mut State| edit_settings(s, |m| m.extensions.page = n)),
            );
        }
    }
    let mut list = card();
    for (row, (i, e)) in entries.skip(page * PAGE).take(PAGE).enumerate() {
        if row != 0 {
            list = list.child(divider());
        }
        list = list.child(entry_row(m, i, e).key(format!("extension-{i}")));
    }
    if count == 0 {
        list = list.child(label("No extensions registered.", 14., SUB).py(16.));
    }
    col()
        .key("extensions-installed")
        .gap(10.)
        .child(head)
        .child(list)
}

fn messages(m: &Model) -> Vec<El> {
    let notice = m
        .installer
        .notice
        .map(|notice| label(notice, 13., SUB).key("extension-notice").wrap());
    let problem = m
        .installer
        .problem
        .as_ref()
        .map(|problem| label(problem, 13., BAD).key("extension-problem").wrap());
    notice.into_iter().chain(problem).collect()
}

pub(super) fn is_managing(m: &Model) -> bool {
    !matches!(m.extensions.review, Load::Idle)
}

pub(super) fn view(m: &Model) -> El {
    if !is_managing(m) {
        return col()
            .key("extensions-list")
            .gap(24.)
            .children(messages(m))
            .child(installed(m))
            .children(browse::view(m));
    }
    let title = m
        .extensions
        .target
        .map_or("New extension", |_| "Manage extension");
    let head = strip(8.).child(label(title, 15., WHITE).grow(1.)).child(
        action("extension-back", "Back").on_press(|s: &mut State| {
            edit_settings(s, |m| {
                m.installer.notice = None;
                m.extensions.close_review();
            });
        }),
    );
    col()
        .key("extension-detail")
        .gap(10.)
        .child(head.key("extension-detail-head"))
        .children(messages(m))
        .child(detail::view(m).key("extension-detail-body"))
}

#[cfg(debug_assertions)]
impl Model {
    pub(crate) fn sample_extensions(
        &mut self,
        dir: &Path,
        index: krad_extensions::index::LoadedIndex,
    ) {
        self.select(EXTENSIONS);
        self.installer.dir = Some(dir.to_owned());
        self.installer.index = Load::Ready(index);
    }

    pub(crate) fn sample_program(&mut self, item: Inspected, status: Status) {
        self.extensions.target = Some(0);
        self.extensions.review = Load::Ready(Arc::new(item));
        self.extensions.program = Some(status);
    }
}
