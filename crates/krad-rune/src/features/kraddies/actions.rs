use super::{adapter, Action, CompassEdit, Model, NewKraddieForm, RoundStatus, StudioForm};
use crate::runtime::profile::{KraddieRecord, Profile};
use krad_domain::{
    Automation, AutomationId, AutomationKey, AutomationName, DigestBook, Kraddie, KraddieCompass,
    KraddieDesign, KraddieId, KraddieName, MemoryLine, MemoryOwner, Switch,
};
use krad_protocol::KraddiesSnapshot;
use krad_store::{KraddieProfileFiles, ShelvedAutomation};
use rune::TextEdit;
use std::collections::HashMap;

impl Model {
    pub(crate) fn can_hatch(&self) -> bool {
        self.studio.is_none() && self.compass_edit.is_none() && self.creating_automation.is_none()
    }

    pub(crate) fn hatch(&mut self, tx: &mut rune::Tx) {
        self.sheet = None;
        self.creating_kraddie
            .get_or_insert_with(NewKraddieForm::default);
        tx.focus("new-kraddie-name", false);
    }

    pub(crate) fn close(&mut self) -> bool {
        if self.sheet.take().is_some() {
            return true;
        }
        if self.creating_automation.take().is_some() {
            return true;
        }
        if self.creating_kraddie.take().is_some() {
            return true;
        }
        if self.studio.take().is_some() {
            return true;
        }
        self.compass_edit.take().is_some()
    }

    pub(crate) fn has_snapshot(&self) -> bool {
        self.live.is_some()
    }

    pub(crate) fn take_action(&mut self) -> Option<Action> {
        self.actions.pop_front()
    }

    pub(crate) fn apply_snapshot(&mut self, snapshot: KraddiesSnapshot) {
        let mut digests: HashMap<KraddieId, DigestBook> = HashMap::new();
        for owned in snapshot.digests {
            if let MemoryOwner::Kraddie(id) = owned.owner {
                digests.insert(id, owned.book);
            }
        }
        self.rounds.clear();
        let mut records: Vec<KraddieRecord> = snapshot
            .kraddies
            .into_iter()
            .map(|state| {
                let id = state.kraddie.id();
                if let Some(started) = state.last_check_in {
                    let status = state
                        .check_ins
                        .latest()
                        .filter(|run| run.started == started)
                        .map_or(RoundStatus::Quiet, |run| {
                            RoundStatus::Run(run.outcome.clone())
                        });
                    self.rounds.insert(id.clone(), status);
                }
                let chats = digests.remove(&id).unwrap_or_default();
                let routines = state
                    .automations
                    .into_iter()
                    .map(|item| ShelvedAutomation {
                        automation: item.automation,
                        history: item.history,
                    })
                    .collect();
                KraddieRecord {
                    person: state.kraddie,
                    profile: KraddieProfileFiles {
                        mind: state.mind,
                        activity: state.activity,
                    },
                    chats,
                    routines,
                }
            })
            .collect();
        records.sort_by_cached_key(|record| record.person.name.as_str().to_lowercase());
        self.selected = records
            .get(self.selected_index(&records))
            .map(|r| r.person.id());
        self.switch_overrides.clear();
        self.forgotten.clear();
        self.running.clear();
        self.compass_overrides.clear();
        self.live = Some(records);
    }

    pub(crate) fn apply(&mut self, update: adapter::Update) {
        match update {
            adapter::Update::Loaded(snapshot) => self.apply_snapshot(*snapshot),
            adapter::Update::Failed(message) => self.notice = Some(message),
            adapter::Update::Refused { action, message } => {
                self.undo(&action);
                self.notice = Some(message);
            }
            adapter::Update::ChatOpened { .. } => {}
        }
    }

    pub(crate) fn refuse_all(&mut self, message: &str) -> bool {
        if self.actions.is_empty() {
            return false;
        }
        while let Some(action) = self.actions.pop_front() {
            self.undo(&action);
        }
        self.notice = Some(message.to_owned());
        true
    }

    fn undo(&mut self, action: &Action) {
        match action {
            Action::SwitchAutomation { automation, .. } => {
                self.switch_overrides.remove(automation);
            }
            Action::RunAutomation(automation) => {
                self.running.remove(automation);
            }
            Action::ForgetMemory { kraddie, line } => {
                self.forgotten
                    .remove(&(kraddie.clone(), line.index, line.text.clone()));
            }
            Action::SaveCompass { kraddie, .. } => {
                self.compass_overrides.remove(kraddie);
            }
            Action::OpenChat(_)
            | Action::RunRounds(_)
            | Action::SaveKraddie { .. }
            | Action::CreateAutomation { .. } => {}
        }
    }

    pub(super) fn dismiss_notice(&mut self) {
        self.notice = None;
    }

    pub(super) fn queue(&mut self, action: Action) {
        self.actions.push_back(action);
    }

    pub(super) fn selected_index(&self, records: &[KraddieRecord]) -> usize {
        self.selected
            .as_ref()
            .and_then(|id| records.iter().position(|r| &r.person.id() == id))
            .unwrap_or_default()
    }

    pub(crate) fn open_selected_chat(&mut self) {
        let selected = self
            .live
            .as_ref()
            .and_then(|records| records.get(self.selected_index(records)))
            .map(|record| record.person.id());
        if let Some(id) = selected {
            self.queue(Action::OpenChat(id));
        }
    }

    pub(super) fn records<'a>(&'a self, profile: &'a Profile) -> &'a [KraddieRecord] {
        self.live.as_deref().unwrap_or(&profile.kraddies)
    }

    pub(super) fn switch_for(&self, key: &AutomationKey, stored: Switch) -> Switch {
        self.switch_overrides.get(key).copied().unwrap_or(stored)
    }

    pub(super) fn toggle_automation(&mut self, key: AutomationKey, current: Switch) {
        let next = current.toggled();
        self.switch_overrides.insert(key.clone(), next);
        self.queue(Action::SwitchAutomation {
            automation: key,
            switch: next,
        });
    }

    pub(super) fn run_automation(&mut self, key: AutomationKey) {
        self.running.insert(key.clone());
        self.queue(Action::RunAutomation(key));
    }

    pub(super) fn open_sheet(&mut self, key: AutomationKey) {
        self.creating_automation = None;
        self.sheet = Some(key);
    }

    pub(super) fn forget_memory(&mut self, kraddie: KraddieId, index: usize, text: String) {
        self.forgotten
            .insert((kraddie.clone(), index, text.clone()));
        self.queue(Action::ForgetMemory {
            kraddie,
            line: MemoryLine { index, text },
        });
    }

    pub(super) fn is_forgotten(&self, kraddie: &KraddieId, index: usize, text: &str) -> bool {
        self.forgotten
            .iter()
            .any(|(id, i, t)| id == kraddie && *i == index && t == text)
    }

    pub(super) fn compass_for<'a>(&'a self, record: &'a KraddieRecord) -> &'a KraddieCompass {
        self.compass_overrides
            .get(&record.person.id())
            .unwrap_or(&record.profile.mind.compass)
    }

    pub(super) fn start_compass_edit(&mut self, kraddie: KraddieId, text: &str) {
        self.compass_edit = Some(CompassEdit {
            kraddie,
            draft: TextEdit::new(text.replace("\r\n", "\n")),
            error: None,
        });
    }

    pub(super) fn save_compass_edit(&mut self) {
        let Some(edit) = &mut self.compass_edit else {
            return;
        };
        match KraddieCompass::try_from(edit.draft.text.clone()) {
            Ok(compass) => {
                let kraddie = edit.kraddie.clone();
                self.compass_overrides
                    .insert(kraddie.clone(), compass.clone());
                self.compass_edit = None;
                self.queue(Action::SaveCompass { kraddie, compass });
            }
            Err(error) => {
                edit.error = Some(error.to_string());
            }
        }
    }

    pub(super) fn toggle_studio(&mut self, person: &Kraddie, compass: &KraddieCompass) {
        if self
            .studio
            .as_ref()
            .is_some_and(|form| form.original.id() == person.id())
        {
            self.studio = None;
            return;
        }
        let bio = compass.standing().unwrap_or_default().to_owned();
        self.studio = Some(StudioForm {
            original: person.clone(),
            name: TextEdit::new(person.name.as_str()),
            harness: person.harness,
            style: person.design.style,
            bio: TextEdit::new(&bio),
            original_bio: bio,
            error: None,
        });
    }

    pub(super) fn save_studio(&mut self) {
        let Some(form) = &mut self.studio else {
            return;
        };
        let name = match form.name.text.parse::<KraddieName>() {
            Ok(name) => name,
            Err(error) => {
                form.error = Some(error.to_string());
                return;
            }
        };
        let bio_changed = form.bio.text != form.original_bio;
        let compass = if bio_changed {
            match KraddieCompass::try_from(form.bio.text.clone()) {
                Ok(compass) => Some(compass),
                Err(error) => {
                    form.error = Some(error.to_string());
                    return;
                }
            }
        } else {
            None
        };
        let mut updated = form.original.clone();
        updated.name = name;
        updated.harness = form.harness;
        if updated.design.style != form.style {
            updated.design = KraddieDesign::kraddie(form.style);
        }
        let id = updated.id();
        let replaced = Some(form.original.id());
        self.studio = None;
        self.queue(Action::SaveKraddie {
            kraddie: Box::new(updated),
            replaced,
        });
        if let Some(compass) = compass {
            self.compass_overrides.insert(id.clone(), compass.clone());
            self.queue(Action::SaveCompass {
                kraddie: id,
                compass,
            });
        }
    }

    pub(super) fn submit_new_kraddie(&mut self) {
        let Some(form) = &mut self.creating_kraddie else {
            return;
        };
        let name = match form.name.text.parse::<KraddieName>() {
            Ok(name) => name,
            Err(error) => {
                form.error = Some(error.to_string());
                return;
            }
        };
        let mut kraddie = Kraddie::new(name, form.harness);
        kraddie.workspace.clone_from(&form.workspace);
        kraddie.design = KraddieDesign::kraddie(form.style);
        self.creating_kraddie = None;
        self.queue(Action::SaveKraddie {
            kraddie: Box::new(kraddie),
            replaced: None,
        });
    }

    pub(super) fn submit_new_automation(&mut self, kraddie: KraddieId, next_id: AutomationId) {
        let Some(form) = &mut self.creating_automation else {
            return;
        };
        if form.owner != kraddie {
            return;
        }
        let name = match form.name.text.parse::<AutomationName>() {
            Ok(name) => name,
            Err(error) => {
                form.error = Some(error.to_string());
                return;
            }
        };
        let mut automation = Automation::new(next_id, name);
        automation.switch = Switch::Off;
        automation.triggers.push(form.trigger.trigger());
        form.instructions
            .text
            .trim()
            .clone_into(&mut automation.instructions);
        if let Err(error) = automation.validate() {
            form.error = Some(error.to_string());
            return;
        }
        self.creating_automation = None;
        self.queue(Action::CreateAutomation {
            kraddie,
            automation: Box::new(automation),
        });
    }
}
