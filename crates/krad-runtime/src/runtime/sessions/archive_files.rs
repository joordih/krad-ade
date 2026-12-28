use krad_chat::forget_engine_session;
use krad_domain::{AgentPreset, ArchivedChat, Edited, EnvironmentName, SessionEdit};
use krad_store::{gateway_sessions_dir, ChatImages};
use std::time::{Duration, Instant};

use crate::runtime::Runtime;

const ARCHIVE_SWEEP_INTERVAL: Duration = Duration::from_hours(1);

fn forget_files(files: &ChatImages, environment: &EnvironmentName, chat: &ArchivedChat) {
    if let Err(error) = files.forget_archived(environment, chat.terminal) {
        tracing::warn!(chat = chat.terminal.as_u64(), %error, "archived chat files stayed");
    }
    if chat.harness != AgentPreset::Gateway {
        return;
    }
    let Some(sessions) = gateway_sessions_dir() else {
        return;
    };
    if let Err(error) = forget_engine_session(&sessions, &chat.resume) {
        tracing::warn!(chat = chat.terminal.as_u64(), %error, "archived Gateway session stayed");
    }
}

impl Runtime {
    pub(in crate::runtime) fn forget_archived(
        &self,
        environment: EnvironmentName,
        chats: Vec<ArchivedChat>,
    ) {
        self.forget_artifacts(
            environment.clone(),
            chats.iter().map(|chat| chat.terminal).collect(),
        );
        let Some(files) = self
            .chat_images
            .clone()
            .filter(|files| files.manages_archives() && !chats.is_empty())
        else {
            return;
        };
        let started = self.jobs.run_reporting(move |_| {
            for chat in &chats {
                forget_files(&files, &environment, chat);
            }
        });
        if let Err(error) = started {
            tracing::warn!(%error, "archived chat files could not be forgotten");
        }
    }

    pub(in crate::runtime) fn tick_archive_sweep(&mut self, now: Instant) {
        let due = self
            .last_archive_sweep
            .is_none_or(|last| now.saturating_duration_since(last) >= ARCHIVE_SWEEP_INTERVAL);
        if due {
            self.sweep_expired_archives();
        }
    }

    pub(in crate::runtime) fn sweep_expired_archives(&mut self) {
        self.last_archive_sweep = Some(self.clock.instant());
        if self
            .chat_images
            .as_ref()
            .is_some_and(|files| !files.manages_archives())
        {
            return;
        }
        let retention = self.settings.current.archive_retention;
        let now = self.clock.wall();
        let stale: Vec<EnvironmentName> = self
            .environments
            .iter()
            .filter(|data| data.archive.has_expired(retention, now))
            .map(|data| data.name.clone())
            .collect();
        for environment in stale {
            let edit = SessionEdit::ExpireArchive { retention, now }.into();
            if let Some(Edited::Deleted(chats)) =
                self.environments
                    .edit(environment.clone(), &edit, None, &mut self.outbox)
            {
                self.forget_archived(environment, chats);
            }
        }
    }
}
