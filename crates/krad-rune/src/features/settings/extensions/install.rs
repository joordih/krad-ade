use super::values::Values;
use super::{Model, EXTENSIONS};
use crate::ui::Load;
use krad_domain::{ExtensionEntry, ExtensionId, ExtensionSecretKey, ExtensionSource};
use krad_extensions::index::{
    add_from_index, load_index, update_from_index, Compatibility, Freshness, IndexEntry,
    LoadedIndex,
};
use krad_extensions::program::read_installed;
use krad_extensions::{add_git, folder_of, inspect, remove, update, ExtensionError};
use krad_store::Secrets;
use rune::{TextEdit, Tx};
use std::path::{Path, PathBuf};

const REVIEW_NEW: &str = "Installed. Review it before you trust it.";
const REVIEW_UPDATED: &str = "Updated. Review the new files before you trust them.";
const UP_TO_DATE: &str = "Already up to date.";

#[derive(Debug)]
pub(super) enum Change {
    Added(ExtensionEntry),
    Updated(ExtensionEntry),
    Current,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Busy {
    Address,
    Extension(ExtensionId),
}

pub(crate) struct Installer {
    pub(super) dir: Option<PathBuf>,
    pub(crate) secrets: Secrets,
    job: Load<Change>,
    busy: Option<Busy>,
    pub(super) problem: Option<String>,
    pub(super) notice: Option<&'static str>,
    leaving: Vec<ExtensionEntry>,
    cleaning: Load<()>,
    pub(super) index: Load<LoadedIndex>,
    pub(super) values: Values,
}

impl Default for Installer {
    fn default() -> Self {
        Self {
            dir: None,
            secrets: Secrets::system(),
            job: Load::Idle,
            busy: None,
            problem: None,
            notice: None,
            leaving: Vec::new(),
            cleaning: Load::Idle,
            index: Load::Idle,
            values: Values::default(),
        }
    }
}

fn clean_up(dir: &Path, secrets: &Secrets, entry: &ExtensionEntry) -> Result<(), String> {
    let declared = match read_installed(&folder_of(dir, entry)) {
        Ok(installed) => installed.map_or_else(Vec::new, |i| i.manifest.contributes.secrets),
        Err(error) => {
            tracing::warn!(extension = %entry.id, %error, "removed extension without its manifest");
            Vec::new()
        }
    };
    for secret in declared {
        let key = ExtensionSecretKey::new(&entry.id, secret.name.as_ref());
        secrets
            .delete_extension_secret(&key)
            .map_err(|error| error.to_string())?;
    }
    remove(dir, entry).map_err(|error| error.to_string())
}

fn moved(dir: &Path, before: &ExtensionEntry, after: ExtensionEntry) -> Change {
    let unchanged = before.trusted.is_some()
        && inspect(dir, after.clone())
            .is_ok_and(|now| before.trusted.as_ref() == Some(&now.fingerprint));
    if unchanged {
        Change::Current
    } else {
        Change::Updated(after)
    }
}

impl Installer {
    pub(super) fn busy(&self) -> Option<&Busy> {
        self.busy.as_ref()
    }

    fn idle(&self) -> bool {
        self.dir.is_some()
            && matches!(self.job, Load::Idle)
            && !matches!(self.cleaning, Load::Pending(_))
    }

    fn run(
        &mut self,
        busy: Busy,
        job: impl FnOnce(&Path) -> Result<Change, ExtensionError> + Send + 'static,
    ) {
        let Some(dir) = self.dir.clone() else {
            return;
        };
        self.problem = None;
        self.notice = None;
        self.busy = Some(busy);
        self.job
            .start(move || job(&dir).map_err(|error| error.to_string()));
    }

    pub(in crate::features::settings) fn saved(&mut self, kept: &[ExtensionEntry]) {
        let Some(dir) = self.dir.clone() else {
            return;
        };
        let (waiting, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.leaving)
            .into_iter()
            .partition(|entry| kept.iter().any(|known| known.id == entry.id));
        self.leaving = waiting;
        if gone.is_empty() {
            return;
        }
        for entry in &gone {
            self.values.forget(&entry.id);
        }
        let secrets = self.secrets.clone();
        self.cleaning.start(move || {
            gone.iter()
                .try_for_each(|entry| clean_up(&dir, &secrets, entry))
        });
    }

    pub(in crate::features::settings) fn keep_all(&mut self) {
        self.leaving.clear();
    }

    pub(super) fn listed_update(&self, entry: &ExtensionEntry) -> bool {
        let Load::Ready(loaded) = &self.index else {
            return false;
        };
        loaded
            .index
            .updates(std::slice::from_ref(entry))
            .iter()
            .any(|update| update.compatibility == Compatibility::Supported)
    }

    pub(super) fn can_update(&self, entry: &ExtensionEntry) -> bool {
        match entry.source {
            ExtensionSource::Git(_) => true,
            ExtensionSource::Pinned { .. } => self.listed_update(entry),
            ExtensionSource::Folder(_) => false,
        }
    }
}

impl Model {
    pub(crate) fn poll_installer(&mut self, dir: Option<&Path>, shown: bool, tx: &mut Tx) -> bool {
        if self.installer.dir.as_deref() != dir {
            self.installer.dir = dir.map(Path::to_owned);
        }
        if shown && self.live() && self.current_section() == Some(EXTENSIONS) {
            self.open_extensions();
        }
        let installer = &mut self.installer;
        let polled = installer.index.poll(tx)
            | installer.job.poll(tx)
            | installer.cleaning.poll(tx)
            | installer.values.poll(dir, tx);
        if let Load::Failed(problem) = &mut installer.cleaning {
            installer.problem = Some(std::mem::take(problem));
            installer.cleaning = Load::Idle;
        }
        polled | self.settle_change() | self.fill_fields()
    }

    fn open_extensions(&mut self) {
        let Some(dir) = self.installer.dir.clone() else {
            return;
        };
        self.installer.values.open(&dir);
        if matches!(self.installer.index, Load::Idle) {
            self.load_extension_index(Freshness::CachedIfFresh);
        }
    }

    pub(super) fn load_extension_index(&mut self, freshness: Freshness) {
        let Some(dir) = self.installer.dir.clone() else {
            return;
        };
        let repository = self.settings.extension_index.clone();
        self.installer.index.start(move || {
            load_index(&dir, &repository, freshness).map_err(|error| {
                if error.is_not_found() {
                    format!("There is no extension index at {repository} yet.")
                } else {
                    format!("The extension index at {repository} could not be loaded: {error}")
                }
            })
        });
    }

    pub(super) fn can_install(&self) -> bool {
        self.can_commit() && self.installer.idle()
    }

    fn settle_change(&mut self) -> bool {
        if matches!(self.installer.job, Load::Ready(_)) && !self.can_commit() {
            return false;
        }
        let change = match std::mem::take(&mut self.installer.job) {
            Load::Failed(problem) => Err(problem),
            Load::Ready(change) => Ok(change),
            waiting => {
                self.installer.job = waiting;
                return false;
            }
        };
        self.installer.busy = None;
        match change {
            Err(problem) => self.installer.problem = Some(problem),
            Ok(Change::Current) => self.installer.notice = Some(UP_TO_DATE),
            Ok(Change::Added(entry)) => {
                self.installer.leaving.retain(|gone| gone.id != entry.id);
                self.commit(|settings| {
                    if !settings.extensions.iter().any(|known| known.id == entry.id) {
                        settings.extensions.push(entry.clone());
                    }
                });
                self.extensions.address = TextEdit::new("");
                self.installer.notice = Some(REVIEW_NEW);
                self.review_installed(&entry.id);
            }
            Ok(Change::Updated(entry)) => {
                self.commit(|settings| {
                    if let Some(known) = settings
                        .extensions
                        .iter_mut()
                        .find(|known| known.id == entry.id)
                    {
                        known.source = entry.source.clone();
                        known.trusted = None;
                    }
                });
                self.installer.notice = Some(REVIEW_UPDATED);
                self.review_installed(&entry.id);
            }
        }
        true
    }

    pub(super) fn review_installed(&mut self, id: &ExtensionId) {
        if self.current_section() != Some(EXTENSIONS) {
            return;
        }
        let index = self.settings.extensions.iter().position(|e| e.id == *id);
        if let Some(index) = index {
            self.review_entry(index);
        }
    }

    pub(super) fn add_from_address(&mut self) {
        let address = self.extensions.address.text.trim().to_owned();
        if address.is_empty() || !self.can_install() {
            return;
        }
        let installed = self.settings.extensions.clone();
        self.installer.run(Busy::Address, move |dir| {
            add_git(dir, &address, &installed).map(Change::Added)
        });
    }

    pub(super) fn install_listed(&mut self, listed: &IndexEntry) {
        let known = self.settings.extensions.iter().any(|e| e.id == listed.id);
        if known || !self.can_install() {
            return;
        }
        let listed = listed.clone();
        self.installer
            .run(Busy::Extension(listed.id.clone()), move |dir| {
                add_from_index(dir, &listed).map(Change::Added)
            });
    }

    pub(super) fn update_extension(&mut self, id: &ExtensionId) {
        if !self.can_install() {
            return;
        }
        let Some(entry) = self.settings.extensions.iter().find(|e| e.id == *id) else {
            return;
        };
        let entry = entry.clone();
        let busy = Busy::Extension(entry.id.clone());
        match &entry.source {
            ExtensionSource::Folder(_) => {}
            ExtensionSource::Git(_) => self.installer.run(busy, move |dir| {
                update(dir, &entry).map(|after| moved(dir, &entry, after))
            }),
            ExtensionSource::Pinned { .. } => {
                let Load::Ready(loaded) = &self.installer.index else {
                    return;
                };
                let index = loaded.index.clone();
                self.installer.run(busy, move |dir| {
                    let after = update_from_index(dir, &entry, &index)?;
                    Ok(after.map_or(Change::Current, Change::Updated))
                });
            }
        }
    }

    pub(super) fn remove_extension(&mut self, id: &ExtensionId) {
        if !self.can_install() {
            return;
        }
        let Some(entry) = self.settings.extensions.iter().find(|e| e.id == *id) else {
            return;
        };
        self.installer.leaving.push(entry.clone());
        self.installer.problem = None;
        self.installer.notice = None;
        self.commit(|settings| settings.extensions.retain(|e| e.id != *id));
        self.extensions.close_review();
    }
}
