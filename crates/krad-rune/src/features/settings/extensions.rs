use super::{card, divider, edit_settings, label, strip, Model, State, EXTENSIONS, SUB, WHITE};
use crate::{ui::widgets::button, ui::Load};
use krad_domain::{ExtensionEntry, ExtensionSource};
use krad_extensions::{Inspected, Trust};
use rune::{col, El, Tx};
use std::{path::Path, sync::Arc};

const PAGE: usize = 6;

#[derive(Default)]
pub(super) struct Browser {
    page: usize,
    review: Load<Arc<Inspected>>,
    target: Option<usize>,
    owner: Arc<()>,
}

fn inspect(dir: &Path, entry: ExtensionEntry) -> Result<Arc<Inspected>, String> {
    let checked = krad_extensions::inspect(dir, entry)
        .map_err(|_| "Cannot inspect this extension. Check its folder and manifest.")?;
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
        self.extensions.review = Load::Idle;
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
}

fn add(s: &mut State, tx: &mut Tx) {
    let Some(dir) = s.home.bridge.profile_dir.clone() else {
        return;
    };
    let Some(m) = s.home.settings_mut().filter(|m| m.editable()) else {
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
                        m.extensions.target = None;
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

fn entry_row(m: &Model, i: usize, entry: &ExtensionEntry) -> El {
    let source = match entry.source {
        ExtensionSource::Folder(_) => "Local folder",
        ExtensionSource::Pinned { .. } => "Pinned commit",
        ExtensionSource::Git(_) => "Git",
    };
    let status = if entry.trusted.is_some() {
        "Fingerprint set"
    } else {
        "Not trusted"
    };
    let toggle = if entry.enabled { "Disable" } else { "Enable" };
    let mut row = strip(8.).py(12.).child(
        col()
            .grow(1.)
            .min_w(0.)
            .child(label(entry.id.as_ref(), 14., WHITE).truncate())
            .child(label(&format!("{source} · {status}"), 12., SUB).wrap()),
    );
    if !m.editable() {
        return row.child(label(
            if entry.enabled { "Enabled" } else { "Disabled" },
            13.,
            SUB,
        ));
    }
    if entry.trusted.is_some() {
        let original = entry.clone();
        row = row.child(
            action(format!("extension-revoke-{i}"), "Revoke trust").on_press(
                move |s: &mut State| {
                    edit_settings(s, |m| m.change_entry(i, &original, |e| e.trusted = None));
                },
            ),
        );
    }
    let original = entry.clone();
    let review = entry.clone();
    row.child(
        action(format!("extension-review-{i}"), "Inspect").on_press(move |s: &mut State| {
            let Some(dir) = s.home.bridge.profile_dir.clone() else {
                return;
            };
            edit_settings(s, |m| {
                if m.editable() && m.settings.extensions.get(i) == Some(&review) {
                    let entry = review.clone();
                    m.extensions.target = Some(i);
                    m.extensions.review.start(move || inspect(&dir, entry));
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

pub(super) fn view(m: &Model) -> El {
    let browser = &m.extensions;
    let mut head = strip(8.).child(label("Registered extensions", 15., WHITE).grow(1.));
    if matches!(browser.review, Load::Idle) {
        if m.editable() {
            head = head.child(action("extension-add", "Add folder").on_press(add));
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
                head = head
                    .child(action(format!("extensions-{title}"), title).on_press(
                        move |s: &mut State| edit_settings(s, |m| m.extensions.page = n),
                    ));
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
        return col().gap(10.).child(head).child(list);
    }
    head = head.child(
        action("extension-back", "Back")
            .on_press(|s: &mut State| edit_settings(s, |m| m.extensions.review = Load::Idle)),
    );
    let body = match &browser.review {
        Load::Ready(item) => review_card(m, item),
        Load::Failed(error) => label(error, 14., SUB).wrap(),
        _ => label("Checking extension files…", 14., SUB),
    };
    col().gap(10.).child(head).child(body)
}

fn review_card(m: &Model, item: &Arc<Inspected>) -> El {
    let mut body = card()
        .py(16.)
        .gap(8.)
        .child(label(item.entry.id.as_ref(), 16., WHITE))
        .child(label(&item.folder.display().to_string(), 13., SUB).wrap());
    for line in details(item) {
        body = body.child(label(&line, 13., WHITE).wrap());
    }
    body = body.child(label(&format!("Fingerprint · {}", item.fingerprint.0), 12., SUB).wrap());
    if !m.accepts(item) {
        return body.child(
            label(
                "Already registered or preferences changed. Go back and inspect again.",
                13.,
                SUB,
            )
            .wrap(),
        );
    }
    if item.trust() == Trust::Trusted {
        return body.child(label("Files match the trusted fingerprint.", 13., SUB));
    }
    let title = if m.extensions.target.is_none() {
        "Trust and add"
    } else {
        "Trust these files"
    };
    let checked = Arc::clone(item);
    body.child(divider()).child(label("Extensions can run code with your permissions. Trust only files you know. Apply saves this decision.",14.,WHITE).wrap())
        .child(action("extension-trust",title).on_press(move |s:&mut State| edit_settings(s,|m|m.approve(&checked))))
}

fn details(item: &Inspected) -> Vec<String> {
    use krad_extensions::api::manifest::{Launch, Permission, Placement};
    let mut lines = Vec::new();
    if let Some(manifest) = item.manifest() {
        lines.push(format!("{} · {}", manifest.name, manifest.version));
        let c = &manifest.contributes;
        lines.push(format!(
            "{} commands · {} views · {} tools · {} secrets · {} host types",
            c.commands.len(),
            c.views.len(),
            c.tools.len(),
            c.secrets.len(),
            c.host_kinds.len()
        ));
        if let Some(program) = &manifest.program {
            lines.push(
                match program.placement {
                    Placement::App => "Program runs on this computer.",
                    Placement::Environment => "Program runs on each environment host.",
                }
                .into(),
            );
            lines.push(match &program.launch {
                Launch::Runtime { runtime, .. } => format!("Launch runtime · {runtime}"),
                Launch::Binary { .. } => "Launches its own executable.".into(),
            });
            for permission in &program.permissions {
                lines.push(
                    match permission {
                        Permission::Terminals => {
                            "May run any command in terminals, including on SSH hosts."
                        }
                        Permission::RunCommands => "May run commands from other extensions.",
                    }
                    .into(),
                );
            }
        }
        if !c.host_kinds.is_empty() {
            lines.push("May run local commands to reach remote hosts.".into());
        }
    }
    let s = &item.summary;
    for (name, values) in [
        ("Languages", &s.languages),
        ("Servers", &s.servers),
        ("Runtimes", &s.server_runtimes),
        ("Toolchains", &s.toolchains),
        ("Locators", &s.locators),
    ] {
        if !values.is_empty() {
            lines.push(format!("{name} · {}", values.join(", ")));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::settings::{Access, Action};
    use krad_domain::Settings;
    use std::fs;

    #[test]
    fn filtering_restarts_pagination_and_keeps_the_registered_index(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut settings = Settings::default();
        let last = PAGE * 2;
        for i in 0..=last {
            settings.extensions.push(ExtensionEntry {
                id: format!("sample-{i}").parse()?,
                source: ExtensionSource::Folder("Sample".into()),
                enabled: false,
                trusted: None,
            });
        }
        let mut m = Model::from_settings(settings);
        m.access = Access::Live;
        m.extensions.page = 1;
        m.query = rune::TextEdit::new(format!(" SAMPLE-{last} "));
        m.section_changed();
        assert_eq!(m.extensions.page, 0);
        assert_eq!(m.current_section(), Some(EXTENSIONS));
        assert!(m.extension_results().map(|(i, _)| i).eq([last]));
        let original = m.settings.extensions[last].clone();
        m.change_entry(last, &original, |e| e.enabled = true);
        assert!(m.settings.extensions[last].enabled);
        assert!(m.settings.extensions[..last].iter().all(|e| !e.enabled));
        m.query = rune::TextEdit::new("Extensions");
        m.section_changed();
        assert_eq!(m.extension_results().count(), last + 1);
        Ok(())
    }

    #[test]
    fn trust_belongs_to_the_reviewed_files_and_only_apply_submits_it(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("krad-review-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let file = dir.join(krad_extensions::api::manifest::MANIFEST_FILE);
        fs::write(
            &file,
            "id = \"docker\"\nname = \"Docker\"\nversion = \"0.1.0\"\napi = \"1.0\"\n",
        )?;
        let item = inspect(&dir, krad_extensions::add_folder(&dir)?)?;
        let mut m = Model::from_settings(Settings::default());
        m.pending.clear();
        m.access = Access::Live;
        m.query = rune::TextEdit::new("Extensions");
        m.section_changed();
        assert_ne!(m.selected, EXTENSIONS);
        assert_eq!(m.current_section(), Some(EXTENSIONS));
        assert_eq!(m.sections[EXTENSIONS].name, "Extensions");
        m.extensions.review = Load::Ready(item.clone());
        m.query = rune::TextEdit::new("Appearance");
        m.section_changed();
        assert!(!m.accepts(&item));
        m.query = rune::TextEdit::new("Extensions");
        m.section_changed();
        m.approve(&item);
        assert_eq!(m.settings.extensions, []);
        m.extensions.review = Load::Ready(item.clone());
        m.approve(&item);
        assert!(!m.accepts(&item));
        assert!(m.take_action().is_none());
        assert_eq!(m.applied().extensions, []);
        let saved = m.settings.extensions[0].clone();
        assert_eq!(inspect(&dir, saved.clone())?.trust(), Trust::Trusted);
        m.discard();
        m.approve(&item);
        assert_eq!(m.settings.extensions, []);
        m.extensions.review = Load::Ready(item.clone());
        m.approve(&item);
        m.request_apply();
        assert_eq!(
            m.take_action(),
            Some(Action::Save(Box::new(m.settings.clone())))
        );
        fs::write(dir.join("changed.txt"), "changed")?;
        assert_eq!(inspect(&dir, saved.clone())?.trust(), Trust::Asked);
        m.set_read_only("locked");
        m.extensions.review = Load::Ready(item.clone());
        m.approve(&item);
        assert_eq!(m.settings.extensions, []);
        m.access = Access::Live;
        m.settings.extensions.push(saved.clone());
        m.extensions.target = Some(0);
        assert!(!m.accepts(&item));
        m.change_entry(0, &item.entry, |e| e.enabled = false);
        assert_eq!(m.settings.extensions, [saved]);
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
