use super::{in_background, Effect, Host, Message};
use krad_domain::{ExtensionEntry, ExtensionFingerprint};
use krad_extensions::api::manifest::ExtensionManifest;
use krad_extensions::api::view::Tone;
use krad_extensions::inspect;
use krad_extensions::program::ProgramLog;
use std::path::{Path, PathBuf};

pub(super) const FILES_CHANGED: &str =
    "Its files changed since you trusted them. Review them to run it again.";
const REVIEW_HINT: &str = "Open Settings › Extensions.";

#[derive(Clone, Debug)]
pub(super) enum State {
    Program {
        manifest: Box<ExtensionManifest>,
        fingerprint: ExtensionFingerprint,
        folder: PathBuf,
    },
    NoProgram,
    Changed {
        name: String,
    },
    Problem(String),
}

#[derive(Clone, Debug)]
pub(super) struct Record {
    pub(super) entry: ExtensionEntry,
    pub(super) state: State,
    pub(super) log: ProgramLog,
    pub(super) vault: krad_store::ExtensionVault,
}

impl Record {
    pub(super) fn manifest(&self) -> Option<&ExtensionManifest> {
        match &self.state {
            State::Program { manifest, .. } => Some(manifest),
            State::NoProgram | State::Changed { .. } | State::Problem(_) => None,
        }
    }

    pub(super) fn folder(&self) -> Option<&Path> {
        match &self.state {
            State::Program { folder, .. } => Some(folder),
            State::NoProgram | State::Changed { .. } | State::Problem(_) => None,
        }
    }

    fn changed_name(&self) -> Option<&str> {
        match &self.state {
            State::Changed { name } => Some(name),
            State::Program { .. } | State::NoProgram | State::Problem(_) => None,
        }
    }

    pub(super) fn is_same_program(&self, other: &Self) -> bool {
        self.vault.same_installation(&other.vault)
            && matches!(
                (&self.state, &other.state),
                (
                    State::Program { fingerprint: own, .. },
                    State::Program { fingerprint: new, .. },
                ) if own == new
            )
    }
}

fn read(dir: &Path, entry: ExtensionEntry, vault: krad_store::ExtensionVault) -> Record {
    let state = match inspect(dir, entry.clone()) {
        Ok(inspected) => match inspected.trusted() {
            Some(trusted) => match trusted.program() {
                Some(program) => State::Program {
                    manifest: Box::new(program.manifest().clone()),
                    fingerprint: program.fingerprint().clone(),
                    folder: program.folder().to_owned(),
                },
                None => State::NoProgram,
            },
            None => State::Changed {
                name: inspected
                    .manifest()
                    .map_or_else(|| entry.id.to_string(), |manifest| manifest.name.clone()),
            },
        },
        Err(error) => State::Problem(error.to_string()),
    };
    Record {
        vault,
        entry,
        state,
        log: ProgramLog::default(),
    }
}

impl Host {
    pub(super) fn reload(&mut self) {
        let Some(dir) = self.dir.clone().filter(|_| self.is_stale) else {
            return;
        };
        self.is_stale = false;
        self.load += 1;
        let load = self.load;
        let entries: Vec<_> = self
            .entries
            .iter()
            .filter(|entry| entry.enabled && entry.trusted.is_some())
            .map(|entry| (entry.clone(), self.secrets.extension_vault(&entry.id)))
            .collect();
        let has_values = self.values.is_some();
        let post = self.post.clone();
        in_background(move || {
            let records = entries
                .into_iter()
                .map(|(entry, vault)| read(&dir, entry, vault))
                .collect::<Vec<_>>();
            let values = (!has_values && !records.is_empty())
                .then(|| krad_store::read_extension_settings_in(&dir))
                .and_then(|read| {
                    read.inspect_err(|error| tracing::warn!(%error, "extension settings not read"))
                        .ok()
                });
            post.send(Message::Loaded {
                load,
                records,
                values,
            });
        });
    }

    pub(super) fn replace_records(&mut self, mut records: Vec<Record>) {
        let mut kept = Vec::new();
        for record in &mut records {
            let Some(known) = self.record(&record.entry.id) else {
                continue;
            };
            record.log = known.log.clone();
            if known.is_same_program(record) {
                kept.push(record.entry.id.clone());
            }
        }
        self.announce_changed(&records);
        let gone: Vec<_> = self
            .slots
            .keys()
            .filter(|key| !kept.contains(&key.extension))
            .cloned()
            .collect();
        for key in gone {
            self.stop(&key);
            self.restarts.remove(&key);
        }
        self.wanted.retain(|key| kept.contains(&key.extension));
        self.marked.retain(|(id, _)| kept.contains(id));
        self.records = records;
        self.activate();
    }

    fn announce_changed(&mut self, records: &[Record]) {
        let notices: Vec<Effect> = records
            .iter()
            .filter(|record| {
                self.record(&record.entry.id)
                    .is_none_or(|known| known.changed_name().is_none())
            })
            .filter_map(Record::changed_name)
            .map(|name| Effect::Toast {
                extension: name.to_owned(),
                tone: Tone::Warning,
                message: format!("{FILES_CHANGED} {REVIEW_HINT}"),
            })
            .collect();
        self.effects.extend(notices);
    }
}

#[cfg(debug_assertions)]
impl Host {
    pub(crate) fn sample(&mut self, manifest: ExtensionManifest) {
        let entry = ExtensionEntry {
            id: manifest.id.clone(),
            source: krad_domain::ExtensionSource::Folder("sample".into()),
            enabled: true,
            trusted: None,
        };
        self.records.push(Record {
            vault: self.secrets.extension_vault(&entry.id),
            entry,
            state: State::Program {
                manifest: Box::new(manifest),
                fingerprint: ExtensionFingerprint(String::new()),
                folder: PathBuf::new(),
            },
            log: ProgramLog::default(),
        });
    }
}
