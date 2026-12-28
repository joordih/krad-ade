use super::launch::announce_values;
use super::questions::Question;
use super::{in_background, wire, Effect, Host, SlotKey};
use krad_domain::{ExtensionId, ExtensionSecret, ExtensionSettings};
use krad_extensions::api::limits::TOAST_INTERVAL;
use krad_extensions::api::manifest::Permission;
use krad_extensions::api::protocol::{
    CloseView, Empty, GetSecret, GetSettings, OpenFile, OpenView, Request, RunCommand, Secret,
    SetSecret, SettingsValues, SubscribeEvents, WorkspaceContext, WorkspaceContextResult,
};
use krad_extensions::api::SecretName;
use krad_extensions::program::{allowed, allowed_notice, AppCall, AppNotice, CallId, ProgramError};
use std::time::Instant;

const NO_SUCH_SECRET: &str = "the extension declares no such secret";
const SECRET_STORE_FAILED: &str = "the secret store failed";

fn delivered(outcome: Result<(), ProgramError>) {
    if let Err(error) = outcome {
        tracing::debug!(%error, "extension answer not delivered");
    }
}

impl Host {
    pub(super) fn answer<R: Request>(&self, key: &SlotKey, id: CallId, result: &R::Result) {
        if let Some(connection) = self.connection(key) {
            delivered(connection.answer::<R>(id, result));
        }
    }

    pub(super) fn refuse(&self, key: &SlotKey, id: CallId, reason: &str) {
        if let Some(connection) = self.connection(key) {
            delivered(connection.refuse(id, reason));
        }
    }

    pub(crate) fn answer_open(&self, key: &SlotKey, id: CallId, opened: Result<(), &str>) {
        match opened {
            Ok(()) => self.answer::<OpenFile>(key, id, &Empty {}),
            Err(reason) => self.refuse(key, id, reason),
        }
    }

    fn permissions(&self, key: &SlotKey) -> Vec<Permission> {
        self.manifest(&key.extension)
            .and_then(|manifest| manifest.program.as_ref())
            .map_or_else(Vec::new, |program| program.permissions.clone())
    }

    pub(super) fn call(&mut self, key: &SlotKey, id: CallId, call: AppCall) {
        if let Err(refusal) = allowed(&self.permissions(key), &call) {
            self.refuse(key, id, &refusal.to_string());
            return;
        }
        match call {
            AppCall::WorkspaceContext => {
                self.answer::<WorkspaceContext>(key, id, &self.context(key));
            }
            AppCall::OpenFile(params) => self.effects.push(Effect::OpenFile {
                key: key.clone(),
                call: id,
                path: params.path,
                position: params.position,
            }),
            AppCall::GetSettings => {
                self.answer::<GetSettings>(key, id, &self.values_of(&key.extension));
            }
            AppCall::GetSecret(params) => self.read_secret(key, id, &params.name),
            AppCall::SetSecret(params) => {
                self.write_secret(key, id, &params.name, params.value.as_ref());
            }
            AppCall::RunCommand(params) => {
                match self.run_command_from(key.environment.as_ref(), params.command, params.target)
                {
                    Ok(()) => self.answer::<RunCommand>(key, id, &Empty {}),
                    Err(reason) => self.refuse(key, id, reason),
                }
            }
            AppCall::SubscribeEvents(params) => {
                if params.kinds.is_empty() {
                    self.subscriptions.remove(key);
                } else {
                    self.subscriptions.insert(key.clone(), params.kinds);
                }
                self.sync_code_host_watch();
                self.answer::<SubscribeEvents>(key, id, &Empty {});
            }
            AppCall::OpenView(params) => match self.open_view(key, params) {
                Ok(()) => self.answer::<OpenView>(key, id, &Empty {}),
                Err(reason) => self.refuse(key, id, reason),
            },
            AppCall::CloseView(view) => {
                self.close_view(key, &view);
                self.answer::<CloseView>(key, id, &Empty {});
            }
            AppCall::Confirm(params) => self.ask(key, id, Question::Confirm(params)),
            AppCall::Pick(params) => self.ask(key, id, Question::Pick(params)),
            AppCall::InputBox(params) => self.ask(key, id, Question::Input(params)),
            AppCall::OpenTerminal(params) => {
                if let Err((id, reason)) = self.open_terminal(key, id, params) {
                    self.refuse(key, id, reason);
                }
            }
        }
    }

    pub(super) fn notice(&mut self, key: &SlotKey, notice: AppNotice, now: Instant) {
        if let Err(refusal) = allowed_notice(&self.permissions(key), &notice) {
            tracing::debug!(extension = %key.extension, %refusal, "extension notice refused");
            return;
        }
        match notice {
            AppNotice::Log(params) => {
                if let Some(record) = self.record(&key.extension) {
                    record.log.push(params.message);
                }
            }
            AppNotice::Toast(params) => {
                let last = self.toasted.get(key);
                if last.is_some_and(|last| now.saturating_duration_since(*last) < TOAST_INTERVAL) {
                    tracing::debug!(extension = %key.extension, "extension toast dropped");
                    return;
                }
                self.toasted.insert(key.clone(), now);
                self.toast(&key.extension, params.tone, params.message);
            }
            AppNotice::Progress(params) => self.effects.push(Effect::Progress {
                key: key.clone(),
                extension: self.title_of(&key.extension),
                params,
            }),
            AppNotice::SetTitlebarItem(params) => {
                let is_declared = self.manifest(&key.extension).is_some_and(|manifest| {
                    manifest
                        .contributes
                        .titlebar_items
                        .iter()
                        .any(|item| item.id == params.item)
                });
                if is_declared {
                    self.titlebar.apply(key, params.bounded());
                }
            }
            AppNotice::PatchView(params) => self.patch_view(key, &params, now),
            AppNotice::SendTerminal(params) => self.send_terminal(key, params),
        }
    }

    fn context(&self, key: &SlotKey) -> WorkspaceContextResult {
        let place = match &key.environment {
            Some(name) => self.world.place(name),
            None => self.world.active_place(),
        };
        let is_shown = place.is_some_and(|place| self.world.active.as_ref() == Some(&place.name));
        let api = self.api_of(&key.extension);
        WorkspaceContextResult {
            environment: place
                .zip(api)
                .and_then(|(place, api)| wire::environment_info(place, api)),
            groups: place.map_or_else(Vec::new, |place| place.groups.clone()),
            active_file: self.world.active_file.clone().filter(|_| is_shown),
            cursor: None,
        }
    }

    pub(super) fn values_of(&self, id: &ExtensionId) -> SettingsValues {
        let Some(manifest) = self.manifest(id) else {
            return SettingsValues::new();
        };
        let kept = self.values.as_ref().map_or_default(|values| values.of(id));
        manifest
            .contributes
            .settings
            .iter()
            .map(|setting| {
                let value = wire::value_of(setting, kept.get(setting.key.as_ref()));
                (setting.key.clone(), wire::setting_value(value))
            })
            .collect()
    }

    pub(crate) fn replace_values(&mut self, values: ExtensionSettings) {
        let ids: Vec<ExtensionId> = self
            .records
            .iter()
            .map(|record| record.entry.id.clone())
            .collect();
        let before: Vec<SettingsValues> = ids.iter().map(|id| self.values_of(id)).collect();
        self.values = Some(values);
        for (id, before) in ids.iter().zip(before) {
            let now = self.values_of(id);
            if now == before {
                continue;
            }
            for (_, connection) in self.running().filter(|(key, _)| key.extension == *id) {
                announce_values(connection, &now);
            }
        }
    }

    fn secret_vault(&self, key: &SlotKey, name: &SecretName) -> Option<krad_store::ExtensionVault> {
        let record = self.record(&key.extension)?;
        record
            .manifest()?
            .contributes
            .secrets
            .iter()
            .any(|secret| secret.name == *name)
            .then(|| record.vault.clone())
    }

    fn read_secret(&self, key: &SlotKey, id: CallId, name: &SecretName) {
        let Some(vault) = self.secret_vault(key, name) else {
            return self.refuse(key, id, NO_SUCH_SECRET);
        };
        let Some(connection) = self.connection(key).cloned() else {
            return;
        };
        let name = name.clone();
        in_background(move || {
            delivered(match vault.find(name.as_ref()) {
                Ok(found) => {
                    let secret = found.map(|(secret, _)| Secret::new(secret.expose().to_owned()));
                    connection.answer::<GetSecret>(id, &secret)
                }
                Err(_) => connection.refuse(id, SECRET_STORE_FAILED),
            });
        });
    }

    fn write_secret(&self, key: &SlotKey, id: CallId, name: &SecretName, value: Option<&Secret>) {
        let Some(vault) = self.secret_vault(key, name) else {
            return self.refuse(key, id, NO_SUCH_SECRET);
        };
        let Some(connection) = self.connection(key).cloned() else {
            return;
        };
        let name = name.clone();
        let value = value.map(|value| ExtensionSecret::new(value.expose().to_owned()));
        in_background(move || {
            let written = match &value {
                Some(secret) => vault.write(name.as_ref(), secret),
                None => vault.delete(name.as_ref()),
            };
            delivered(match written {
                Ok(()) => connection.answer::<SetSecret>(id, &Empty {}),
                Err(_) => connection.refuse(id, SECRET_STORE_FAILED),
            });
        });
    }
}
