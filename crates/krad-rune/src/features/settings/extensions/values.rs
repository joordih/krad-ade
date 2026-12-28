use super::{action, line_field, Model};
use crate::{
    features::settings::{card, divider, edit_settings, HOVER},
    runtime::extensions::wire::value_of,
    ui::widgets::{c, label, strip, switch, BAD, MUTED, SELECTED, SUB, WHITE},
    ui::Load,
    State,
};
use krad_domain::{
    ExtensionId, ExtensionSecret, ExtensionSecretKey, ExtensionSettingValue as Value,
    ExtensionSettings,
};
use krad_extensions::api::manifest::{ExtensionManifest, SettingContribution, SettingKind};
use krad_extensions::api::{SecretName, SettingKey};
use rune::{col, row, El, TextEdit, Tx};
use std::collections::BTreeMap;
use std::path::Path;

const NOT_A_NUMBER: &str = "Enter a number";
const SECRET_SAVED: &str = "Secret saved.";
const SECRET_FORGOTTEN: &str = "Secret forgotten.";
const SAVED_AT_ONCE: &str = "These values are saved as you change them, without Apply.";
const SECRETS_NOTE: &str =
    "Secrets are kept in the system keyring, or in the configuration folder when there is none.";
const CONTROL_WIDTH: f32 = 320.;

#[derive(Default)]
pub(super) struct Values {
    kept: Option<ExtensionSettings>,
    reading: Load<ExtensionSettings>,
    writing: Load<()>,
    storing: Load<&'static str>,
    unsaved: bool,
    is_told: bool,
    forgotten: Vec<ExtensionId>,
    pub(super) problem: Option<String>,
}

impl Values {
    pub(super) fn open(&mut self, dir: &Path) {
        if self.kept.is_none() && matches!(self.reading, Load::Idle) {
            let dir = dir.to_owned();
            self.reading.start(move || {
                krad_store::read_extension_settings_in(&dir)
                    .map_err(|error| format!("Extension settings could not be read: {error}"))
            });
        }
    }

    pub(super) fn poll(&mut self, dir: Option<&Path>, tx: &mut Tx) -> bool {
        let changed = self.reading.poll(tx) | self.writing.poll(tx) | self.storing.poll(tx);
        if let Load::Ready(read) = &mut self.reading {
            self.kept = Some(std::mem::take(read));
            self.reading = Load::Idle;
            for id in std::mem::take(&mut self.forgotten) {
                self.forget(&id);
            }
        }
        if let (Load::Failed(problem), None) = (&self.reading, &self.problem) {
            self.problem = Some(problem.clone());
        }
        if let Load::Failed(problem) = &mut self.writing {
            self.problem = Some(std::mem::take(problem));
            self.writing = Load::Idle;
        }
        let is_writing = matches!(self.writing, Load::Pending(_));
        if let (true, false, Some(dir), Some(kept)) = (self.unsaved, is_writing, dir, &self.kept) {
            let (dir, kept) = (dir.to_owned(), kept.clone());
            self.unsaved = false;
            self.writing.start(move || {
                krad_store::write_extension_settings_in(&dir, &kept)
                    .map_err(|error| format!("Extension settings could not be saved: {error}"))
            });
            self.writing.poll(tx);
        }
        changed
    }

    fn take_changed(&mut self) -> Option<ExtensionSettings> {
        if std::mem::replace(&mut self.is_told, true) {
            return None;
        }
        self.kept.clone()
    }

    pub(super) fn ready(&self) -> bool {
        self.kept.is_some()
    }

    pub(super) fn is_storing(&self) -> bool {
        matches!(self.storing, Load::Pending(_))
    }

    pub(super) fn dismiss_secret_note(&mut self) {
        if !self.is_storing() {
            self.storing = Load::Idle;
        }
    }

    fn set(&mut self, id: &ExtensionId, key: &SettingKey, value: Value) {
        if let Some(kept) = &mut self.kept {
            kept.set(id, key.as_ref(), value);
            self.unsaved = true;
            self.is_told = false;
            self.problem = None;
        }
    }

    pub(super) fn forget(&mut self, id: &ExtensionId) {
        match &mut self.kept {
            Some(kept) => {
                kept.forget(id);
                self.unsaved = true;
                self.is_told = false;
            }
            None => self.forgotten.push(id.clone()),
        }
    }

    fn of(&self, id: &ExtensionId) -> BTreeMap<String, Value> {
        self.kept
            .as_ref()
            .map_or_else(BTreeMap::new, |kept| kept.of(id))
    }
}

fn typed(kind: &SettingKind, text: &str) -> Result<Value, String> {
    let SettingKind::Number { min, max, .. } = kind else {
        return Ok(Value::Text(text.to_owned()));
    };
    let number = text.trim().parse::<f64>().ok().filter(|n| n.is_finite());
    let fits = number.filter(|n| min.is_none_or(|min| *n >= min) && max.is_none_or(|m| *n <= m));
    fits.map(Value::Number).ok_or_else(|| match (min, max) {
        (Some(min), Some(max)) => format!("{NOT_A_NUMBER} between {min} and {max}."),
        (Some(min), None) => format!("{NOT_A_NUMBER} of {min} or more."),
        (None, Some(max)) => format!("{NOT_A_NUMBER} of {max} or less."),
        (None, None) => format!("{NOT_A_NUMBER}."),
    })
}

fn text_of(value: &Value) -> String {
    match value {
        Value::Toggle(on) => on.to_string(),
        Value::Number(number) => number.to_string(),
        Value::Text(text) => text.clone(),
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Slot {
    Setting(SettingKey),
    Secret(SecretName),
}

pub(super) struct Field {
    slot: Slot,
    pub(super) edit: TextEdit,
    problem: Option<String>,
}

fn fields_of(manifest: &ExtensionManifest, kept: &BTreeMap<String, Value>) -> Vec<Field> {
    let settings = manifest
        .contributes
        .settings
        .iter()
        .filter(|setting| {
            matches!(
                setting.kind,
                SettingKind::Text { .. } | SettingKind::Number { .. }
            )
        })
        .map(|setting| Field {
            slot: Slot::Setting(setting.key.clone()),
            edit: TextEdit::new(text_of(&value_of(setting, kept.get(setting.key.as_ref())))),
            problem: None,
        });
    let secrets = manifest.contributes.secrets.iter().map(|secret| Field {
        slot: Slot::Secret(secret.name.clone()),
        edit: TextEdit::new("").secure(),
        problem: None,
    });
    settings.chain(secrets).collect()
}

impl Model {
    pub(crate) fn take_extension_values(&mut self) -> Option<ExtensionSettings> {
        self.installer.values.take_changed()
    }

    fn reviewed_manifest(&self) -> Option<&ExtensionManifest> {
        self.extensions.target?;
        match &self.extensions.review {
            Load::Ready(item) => item.manifest(),
            _ => None,
        }
    }

    pub(super) fn fill_fields(&mut self) -> bool {
        if self.extensions.fields.is_some() || !self.installer.values.ready() {
            return false;
        }
        let Some(manifest) = self.reviewed_manifest() else {
            return false;
        };
        let fields = fields_of(manifest, &self.installer.values.of(&manifest.id));
        self.extensions.fields = Some(fields);
        true
    }

    fn set_extension_value(&mut self, key: &SettingKey, value: Value) {
        let Some(id) = self.reviewed_manifest().map(|manifest| manifest.id.clone()) else {
            return;
        };
        if self.live() {
            self.installer.values.set(&id, key, value);
        }
    }

    fn submit_field(&mut self, index: usize) {
        let Some(manifest) = self.reviewed_manifest().cloned() else {
            return;
        };
        let Some(field) = self
            .extensions
            .fields
            .as_mut()
            .and_then(|fields| fields.get_mut(index))
        else {
            return;
        };
        let text = field.edit.text.clone();
        field.problem = None;
        match &field.slot {
            Slot::Setting(key) => {
                let Some(setting) = manifest
                    .contributes
                    .settings
                    .iter()
                    .find(|setting| setting.key == *key)
                else {
                    return;
                };
                match typed(&setting.kind, &text) {
                    Ok(value) => self.set_extension_value(&setting.key, value),
                    Err(problem) => field.problem = Some(problem),
                }
            }
            Slot::Secret(name) => {
                if text.is_empty() {
                    return;
                }
                let key = ExtensionSecretKey::new(&manifest.id, name.as_ref());
                self.store_secret(key, Some(ExtensionSecret::new(text)), index);
            }
        }
    }

    fn store_secret(
        &mut self,
        key: ExtensionSecretKey,
        secret: Option<ExtensionSecret>,
        index: usize,
    ) {
        if !self.live() || self.installer.values.is_storing() {
            return;
        }
        if let Some(field) = self
            .extensions
            .fields
            .as_mut()
            .and_then(|fields| fields.get_mut(index))
        {
            field.edit = TextEdit::new("").secure();
        }
        let secrets = self.installer.secrets.clone();
        self.installer.values.storing.start(move || {
            match &secret {
                Some(secret) => secrets
                    .write_extension_secret(&key, secret)
                    .map(|()| SECRET_SAVED),
                None => secrets
                    .delete_extension_secret(&key)
                    .map(|()| SECRET_FORGOTTEN),
            }
            .map_err(|error| error.to_string())
        });
    }

    fn forget_secret(&mut self, index: usize) {
        let Some(id) = self.reviewed_manifest().map(|manifest| manifest.id.clone()) else {
            return;
        };
        let key = match self.extensions.fields.as_ref().and_then(|f| f.get(index)) {
            Some(Field {
                slot: Slot::Secret(name),
                ..
            }) => ExtensionSecretKey::new(&id, name.as_ref()),
            _ => return,
        };
        self.store_secret(key, None, index);
    }
}

fn titled(title: &str, description: Option<&str>, problem: Option<&str>, control: El) -> El {
    let mut words = col()
        .grow(1.)
        .min_w(0.)
        .gap(2.)
        .child(label(&super::plain_title(title), 14., WHITE).wrap());
    if let Some(description) = description {
        words = words.child(label(&super::plain_text(description), 13., SUB).wrap());
    }
    if let Some(problem) = problem {
        words = words.child(label(problem, 13., BAD).key("problem").wrap());
    }
    strip(24.).py(12.).child(words).child(control)
}

fn field_control(index: usize, name: &str, field: &Field, live: bool) -> El {
    let mut control = strip(8.).w(CONTROL_WIDTH).child(line_field(
        &field.edit,
        format!("extension-field-{index}"),
        &super::plain_title(name),
        "",
        move |s| {
            Some(
                &mut s
                    .home
                    .settings_mut()?
                    .extensions
                    .fields
                    .as_mut()?
                    .get_mut(index)?
                    .edit,
            )
        },
        move |m| m.submit_field(index),
    ));
    if live {
        control = control.child(
            action(format!("extension-field-save-{index}"), "Save")
                .on_press(move |s: &mut State| edit_settings(s, |m| m.submit_field(index))),
        );
        if matches!(field.slot, Slot::Secret(_)) {
            control = control.child(
                action(format!("extension-field-forget-{index}"), "Forget")
                    .on_press(move |s: &mut State| edit_settings(s, |m| m.forget_secret(index))),
            );
        }
    }
    control
}

fn toggle(setting: &SettingContribution, on: bool, live: bool) -> El {
    let control = switch(on, true)
        .key(format!("extension-setting-{}", setting.key))
        .role("switch")
        .checked(on)
        .label(super::plain_title(&setting.title));
    if !live {
        return control.aria_disabled(true);
    }
    let key = setting.key.clone();
    control
        .focusable(true)
        .press_on_return()
        .on_press(move |s: &mut State| {
            edit_settings(s, |m| m.set_extension_value(&key, Value::Toggle(!on)));
        })
}

fn choices(setting: &SettingContribution, chosen: &str, live: bool) -> El {
    let SettingKind::Choice { options, .. } = &setting.kind else {
        return row();
    };
    let mut group = row()
        .gap(4.)
        .role("radiogroup")
        .label(super::plain_title(&setting.title));
    for (index, option) in options.iter().enumerate() {
        let is_chosen = option.value == chosen;
        let title = super::plain_title(&option.label);
        let mut item = strip(0.)
            .key(format!("extension-setting-{}-{index}", setting.key))
            .label(title.clone())
            .role("radio")
            .checked(is_chosen)
            .h(28.)
            .px(10.)
            .radius(6.)
            .child(label(&title, 13., if is_chosen { WHITE } else { SUB }));
        if is_chosen {
            item = item.fill(c(SELECTED));
        }
        if live {
            let (key, value) = (setting.key.clone(), option.value.clone());
            item = item
                .focusable(true)
                .press_on_return()
                .hover_fill(crate::ui::theme::overlay(HOVER))
                .on_press(move |s: &mut State| {
                    edit_settings(s, |m| {
                        m.set_extension_value(&key, Value::Text(value.clone()));
                    });
                });
        }
        group = group.child(item);
    }
    group
}

pub(super) fn view(m: &Model) -> Option<El> {
    let manifest = m.reviewed_manifest()?;
    let contributes = &manifest.contributes;
    if contributes.settings.is_empty() && contributes.secrets.is_empty() {
        return None;
    }
    let values = &m.installer.values;
    let mut page = col()
        .key("extension-values")
        .gap(10.)
        .child(label("Settings", 15., WHITE));
    if let Some(problem) = &values.problem {
        page = page.child(
            label(problem, 13., BAD)
                .key("extension-values-problem")
                .wrap(),
        );
    }
    let Some(fields) = &m.extensions.fields else {
        return Some(page);
    };
    let kept = values.of(&manifest.id);
    let live = m.live();
    let slot = |wanted: &Slot| {
        fields
            .iter()
            .enumerate()
            .find(|(_, field)| field.slot == *wanted)
    };
    let mut rows = Vec::new();
    for setting in &contributes.settings {
        let field = slot(&Slot::Setting(setting.key.clone()));
        let control = match (value_of(setting, kept.get(setting.key.as_ref())), field) {
            (Value::Toggle(on), _) => toggle(setting, on, live),
            (_, Some((index, field))) => field_control(index, &setting.title, field, live),
            (value, None) => choices(setting, &text_of(&value), live),
        };
        rows.push(titled(
            &setting.title,
            setting.description.as_deref(),
            field.and_then(|(_, field)| field.problem.as_deref()),
            control,
        ));
    }
    for secret in &contributes.secrets {
        if let Some((index, field)) = slot(&Slot::Secret(secret.name.clone())) {
            rows.push(titled(
                &secret.title,
                secret.description.as_deref(),
                None,
                field_control(index, &secret.title, field, live),
            ));
        }
    }
    let mut group = card();
    for (index, item) in rows.into_iter().enumerate() {
        if index > 0 {
            group = group.child(divider());
        }
        group = group.child(item);
    }
    page = page.child(group);
    if !contributes.settings.is_empty() {
        page = page.child(label(SAVED_AT_ONCE, 13., MUTED).wrap());
    }
    if !contributes.secrets.is_empty() {
        page = page.child(label(SECRETS_NOTE, 13., MUTED).wrap());
    }
    Some(match &values.storing {
        Load::Ready(done) => page.child(label(done, 13., SUB).key("extension-secret-state")),
        Load::Failed(problem) => page.child(
            label(problem, 13., BAD)
                .key("extension-secret-state")
                .wrap(),
        ),
        _ => page,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn setting(kind: SettingKind) -> Result<SettingContribution, Box<dyn std::error::Error>> {
        Ok(SettingContribution {
            key: "sample".parse()?,
            title: "Sample".into(),
            description: None,
            kind,
        })
    }

    #[test]
    fn a_kept_value_of_another_type_or_an_unknown_choice_gives_the_default() -> TestResult {
        let toggle = setting(SettingKind::Toggle { default: true })?;
        assert_eq!(value_of(&toggle, None), Value::Toggle(true));
        assert_eq!(
            value_of(&toggle, Some(&Value::Toggle(false))),
            Value::Toggle(false)
        );
        assert_eq!(
            value_of(&toggle, Some(&Value::Text("no".into()))),
            Value::Toggle(true)
        );
        let choice = setting(SettingKind::Choice {
            options: vec![krad_extensions::api::manifest::SettingOption {
                value: "left".into(),
                label: "Left".into(),
            }],
            default: "left".into(),
        })?;
        assert_eq!(
            value_of(&choice, Some(&Value::Text("gone".into()))),
            Value::Text("left".into())
        );
        Ok(())
    }

    #[test]
    fn a_number_outside_its_range_is_explained() {
        let kind = SettingKind::Number {
            default: 5.,
            min: Some(1.),
            max: Some(120.),
        };
        assert_eq!(typed(&kind, " 7.5 "), Ok(Value::Number(7.5)));
        for text in ["0", "121", "NaN", "soon", ""] {
            assert_eq!(
                typed(&kind, text),
                Err("Enter a number between 1 and 120.".into())
            );
        }
    }
}
