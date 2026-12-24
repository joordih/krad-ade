use krad_domain::{AppearanceMode, CloudProcessId, CloudRunnerId, McpProjectTrust, Settings};
use krad_protocol::{EventKind, Reply, SettingsCommand};
use krad_store::{config_dir, settings_file_in, LayoutWriter};
use std::path::{Path, PathBuf};
use std::sync::mpsc::SyncSender;

use crate::input::Input;

#[derive(Clone, Debug, Default)]
pub struct SettingsSetup {
    pub settings: Settings,
    pub file: Option<PathBuf>,
}

impl SettingsSetup {
    #[must_use]
    pub fn in_config_folder(settings: Settings) -> Self {
        Self {
            settings,
            file: config_dir().map(|dir| settings_file_in(&dir)),
        }
    }
}

#[derive(Debug)]
pub(crate) struct AppSettings {
    pub(crate) current: Settings,
    writer: Option<LayoutWriter>,
    dirty: bool,
    write_failed: bool,
}

impl AppSettings {
    pub(crate) fn start(setup: SettingsSetup, inbox: &SyncSender<Input>) -> Self {
        let inbox = inbox.clone();
        let writer = setup.file.and_then(|file| {
            LayoutWriter::spawn_reporting(file, move |error| {
                if inbox
                    .send(Input::SettingsNotSaved(error.to_string()))
                    .is_err()
                {
                    tracing::trace!("the settings failed to save after the runtime stopped");
                }
            })
        });
        Self {
            current: setup.settings,
            writer,
            dirty: false,
            write_failed: false,
        }
    }

    pub(crate) fn execute(
        &mut self,
        command: SettingsCommand,
        outbox: &mut Vec<EventKind>,
    ) -> Option<Reply> {
        match command {
            SettingsCommand::Save { mut settings } => {
                settings.cloud.keep_runtime_fields_from(&self.current.cloud);
                settings.mcp.keep_projects_from(&self.current.mcp);
                self.dirty |= self.write_failed;
                if *settings != self.current {
                    self.current = (*settings).clone();
                    self.dirty = true;
                    outbox.push(EventKind::SettingsChanged { settings });
                }
                Some(Reply::Accepted)
            }
            SettingsCommand::ToggleAppearance { system_dark } => {
                let dark = match self.current.appearance {
                    AppearanceMode::System => system_dark,
                    AppearanceMode::Light => false,
                    AppearanceMode::Dark => true,
                };
                self.current.appearance = if dark {
                    AppearanceMode::Light
                } else {
                    AppearanceMode::Dark
                };
                self.dirty = true;
                outbox.push(EventKind::SettingsChanged {
                    settings: self.snapshot(),
                });
                Some(Reply::Accepted)
            }
            SettingsCommand::StepInterfaceScale { step } => {
                let tuning = &mut self.current.theme_tuning;
                let scale = tuning.interface_scale.stepped(step);
                if scale != tuning.interface_scale {
                    tuning.interface_scale = scale;
                    self.dirty = true;
                    outbox.push(EventKind::SettingsChanged {
                        settings: self.snapshot(),
                    });
                }
                Some(Reply::Accepted)
            }
            SettingsCommand::SetMcpProjectTrust { folder, trust } => {
                self.trust_mcp_project(&folder, trust, outbox);
                Some(Reply::Accepted)
            }
            SettingsCommand::ForgetMcpProjectTrust { folder } => {
                self.forget_mcp_project(&folder, outbox);
                Some(Reply::Accepted)
            }
            SettingsCommand::Unknown => None,
        }
    }

    pub(crate) fn trust_mcp_project(
        &mut self,
        folder: &Path,
        trust: McpProjectTrust,
        outbox: &mut Vec<EventKind>,
    ) {
        if self.current.mcp.project_trust(folder) == Some(trust) {
            return;
        }
        self.current.mcp.set_project_trust(folder, trust);
        self.dirty = true;
        outbox.push(EventKind::SettingsChanged {
            settings: Box::new(self.current.clone()),
        });
    }

    pub(crate) fn forget_mcp_project(&mut self, folder: &Path, outbox: &mut Vec<EventKind>) {
        if self.current.mcp.project_trust(folder).is_none() {
            return;
        }
        self.current.mcp.forget_project(folder);
        self.dirty = true;
        outbox.push(EventKind::SettingsChanged {
            settings: Box::new(self.current.clone()),
        });
    }

    pub(crate) fn take_cloud_stops(
        &mut self,
        runner: CloudRunnerId,
        outbox: &mut Vec<EventKind>,
    ) -> Vec<CloudProcessId> {
        let stops = self.current.cloud.take_stops(runner);
        if !stops.is_empty() {
            self.dirty = true;
            outbox.push(EventKind::SettingsChanged {
                settings: Box::new(self.current.clone()),
            });
        }
        stops
    }

    pub(crate) fn queue_cloud_stop(
        &mut self,
        runner: CloudRunnerId,
        process: CloudProcessId,
        outbox: &mut Vec<EventKind>,
    ) {
        self.current.cloud.queue_stop(runner, process);
        self.dirty = true;
        outbox.push(EventKind::SettingsChanged {
            settings: Box::new(self.current.clone()),
        });
    }

    pub(crate) fn not_saved(&mut self, error: String, outbox: &mut Vec<EventKind>) {
        self.write_failed = true;
        tracing::warn!(%error, "could not save the settings");
        outbox.push(EventKind::SettingsNotSaved { error });
    }

    pub(crate) fn flush(&mut self) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        if let Some(writer) = &self.writer {
            self.write_failed = false;
            writer.persist(&self.current);
        }
    }

    pub(crate) fn settle(&mut self, settled: impl FnOnce() + Send + 'static) {
        self.flush();
        match &self.writer {
            Some(writer) => writer.then(settled),
            None => settled(),
        }
    }

    pub(crate) fn snapshot(&self) -> Box<Settings> {
        Box::new(self.current.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{InterfaceScale, ScaleStep};
    use std::sync::mpsc::sync_channel;

    #[test]
    fn toggling_uses_the_current_mode_and_keeps_all_other_settings() {
        for system_dark in [false, true] {
            let (inbox, _input) = sync_channel(1);
            let mut kept = AppSettings::start(SettingsSetup::default(), &inbox);
            kept.current.appearance = AppearanceMode::System;
            kept.current.interface_font.family = Some("Test".into());
            let mut expected = kept.current.clone();
            for dark in [!system_dark, system_dark] {
                let mut events = Vec::new();
                let result = kept.execute(
                    SettingsCommand::ToggleAppearance { system_dark },
                    &mut events,
                );
                assert_eq!(result, Some(Reply::Accepted));
                expected.appearance = if dark {
                    AppearanceMode::Dark
                } else {
                    AppearanceMode::Light
                };
                assert_eq!(kept.current, expected);
                assert!(kept.dirty);
                assert_eq!(
                    events,
                    vec![EventKind::SettingsChanged {
                        settings: Box::new(expected.clone())
                    }]
                );
                kept.flush();
            }
        }
    }

    #[test]
    fn stepping_the_interface_scale_is_kept_and_announced_until_its_bound() {
        let (inbox, _input) = sync_channel(1);
        let mut kept = AppSettings::start(SettingsSetup::default(), &inbox);
        let bigger = SettingsCommand::StepInterfaceScale {
            step: ScaleStep::Bigger,
        };
        let mut events = Vec::new();
        assert_eq!(
            kept.execute(bigger.clone(), &mut events),
            Some(Reply::Accepted)
        );
        assert_eq!(kept.current.theme_tuning.interface_scale.percent(), 110);
        assert_eq!(
            events,
            vec![EventKind::SettingsChanged {
                settings: kept.snapshot()
            }]
        );
        assert!(kept.dirty);

        let largest = InterfaceScale::new(InterfaceScale::MAX);
        kept.current.theme_tuning.interface_scale = largest;
        events.clear();
        assert_eq!(kept.execute(bigger, &mut events), Some(Reply::Accepted));
        assert_eq!(kept.current.theme_tuning.interface_scale, largest);
        assert_eq!(events, []);
    }

    #[test]
    fn queued_stops_of_a_runner_are_taken_once_and_announced(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut settings = Settings::default();
        let gpu = settings.cloud.add("gpu".parse()?, "me@gpu".parse()?);
        let other = settings.cloud.add("other".parse()?, "me@other".parse()?);
        let process: CloudProcessId = "api-2-a1b2c3".parse()?;
        settings.cloud.queue_stop(gpu, process.clone());
        settings.cloud.queue_stop(other, "web-3-d4e5f6".parse()?);
        let (inbox, _input) = sync_channel(1);
        let mut kept = AppSettings::start(
            SettingsSetup {
                settings,
                file: None,
            },
            &inbox,
        );
        let mut outbox = Vec::new();
        assert_eq!(kept.take_cloud_stops(gpu, &mut outbox), vec![process]);
        assert!(matches!(
            outbox.as_slice(),
            [EventKind::SettingsChanged { .. }]
        ));
        assert_eq!(kept.take_cloud_stops(gpu, &mut outbox), Vec::new());
        assert_eq!(outbox.len(), 1);
        assert_eq!(kept.current.cloud.take_stops(other).len(), 1);
        Ok(())
    }

    #[test]
    fn whole_struct_save_preserves_runtime_owned_cloud_stops_and_mcp_projects(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut settings = Settings::default();
        let kept_runner = settings.cloud.add("kept".parse()?, "me@kept".parse()?);
        let dropped_runner = settings.cloud.add("drop".parse()?, "me@drop".parse()?);
        let kept_proc: CloudProcessId = "api-1-aaaaaa".parse()?;
        settings.cloud.queue_stop(kept_runner, kept_proc.clone());
        settings
            .cloud
            .queue_stop(dropped_runner, "web-2-bbbbbb".parse()?);
        let folder = PathBuf::from("/work/trusted-repo");
        settings
            .mcp
            .set_project_trust(&folder, McpProjectTrust::Trusted);

        let (inbox, _input) = sync_channel(1);
        let mut kept = AppSettings::start(
            SettingsSetup {
                settings,
                file: None,
            },
            &inbox,
        );
        let mut outbox = Vec::new();
        let mut stale = Settings::default();
        let _ = stale.cloud.add("kept".parse()?, "me@kept".parse()?);
        assert_eq!(
            kept.execute(
                SettingsCommand::Save {
                    settings: Box::new(stale)
                },
                &mut outbox
            ),
            Some(Reply::Accepted)
        );
        assert_eq!(
            kept.current.mcp.project_trust(&folder),
            Some(McpProjectTrust::Trusted)
        );
        assert_eq!(
            kept.take_cloud_stops(kept_runner, &mut outbox),
            vec![kept_proc]
        );
        assert_eq!(kept.take_cloud_stops(dropped_runner, &mut outbox), []);

        assert_eq!(
            kept.execute(
                SettingsCommand::SetMcpProjectTrust {
                    folder: folder.clone(),
                    trust: McpProjectTrust::Ignored,
                },
                &mut outbox
            ),
            Some(Reply::Accepted)
        );
        assert_eq!(
            kept.current.mcp.project_trust(&folder),
            Some(McpProjectTrust::Ignored)
        );
        assert_eq!(
            kept.execute(
                SettingsCommand::ForgetMcpProjectTrust {
                    folder: folder.clone(),
                },
                &mut outbox
            ),
            Some(Reply::Accepted)
        );
        assert_eq!(kept.current.mcp.project_trust(&folder), None);
        Ok(())
    }
}
