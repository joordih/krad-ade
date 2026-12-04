mod generation;
mod rows;
mod sheet;

pub(super) use generation::LoadGeneration;

use gpui_kit::component::diff::DiffState;
use gpui_kit::{Context, Entity, SharedString, Window};
use krad_domain::{EnvironmentName, FilePatch, HunkFingerprint, SessionChanges, SessionId};
use krad_protocol::{
    ChangesAct, ChangesCommand, ChangesRead, Command, Reply, RequestId, SessionChangesRead,
};

use super::problems::toast_kind;
use std::collections::HashSet;

use rows::{display_patch, ReviewedFile};

use super::diff_view::{new_diff_state, parse_files};

use super::EnvironmentShell;

#[derive(Default)]
pub(super) struct SessionChangesUi {
    review: Option<SessionReview>,
}

impl SessionChangesUi {
    pub(super) const fn sheet_shown(&self) -> bool {
        self.review.is_some()
    }
}

struct SessionReview {
    env: EnvironmentName,
    session: SessionId,
    load: ReviewLoad,
    awaiting: Option<RequestId>,
    diff: Entity<DiffState>,
    shown: String,
}

enum ReviewLoad {
    Reading,
    NoRepository,
    Failed(String),
    Ready { files: Vec<ReviewedFile> },
}

fn close(this: &mut EnvironmentShell, _: &mut Window, cx: &mut Context<EnvironmentShell>) {
    this.session_changes.review = None;
    cx.notify();
}

impl EnvironmentShell {
    fn current_session_id(&self, env: &EnvironmentName) -> Option<SessionId> {
        self.envs
            .get(env)?
            .data
            .current_session()
            .map(|session| session.id)
    }

    fn session_changes_of(
        &self,
        env: &EnvironmentName,
        session: SessionId,
    ) -> Option<&SessionChanges> {
        self.envs.get(env)?.data.session(session)?.changes.as_ref()
    }

    pub(super) fn capture_session_baseline(&mut self, _: &mut Context<Self>) {
        let env = self.active.clone();
        let Some(session) = self.current_session_id(&env) else {
            return;
        };
        if self.session_changes_of(&env, session).is_some() {
            return;
        }
        self.runtime.client.post(Command::Changes(ChangesCommand {
            environment: env,
            session,
            act: ChangesAct::Capture,
        }));
    }

    pub(super) fn open_session_changes(&mut self, cx: &mut Context<Self>) {
        let env = self.active.clone();
        let Some(session) = self.current_session_id(&env) else {
            return;
        };
        self.session_changes.review = Some(SessionReview {
            env,
            session,
            load: ReviewLoad::Reading,
            awaiting: None,
            diff: new_diff_state(Vec::new(), cx),
            shown: String::new(),
        });
        self.load_session_changes(ChangesAct::Read, cx);
    }

    pub(super) fn reload_session_changes(&mut self, cx: &mut Context<Self>) {
        if self.session_changes.review.is_some() {
            self.load_session_changes(ChangesAct::Read, cx);
        }
    }

    fn restart_session_changes(&mut self, cx: &mut Context<Self>) {
        self.load_session_changes(ChangesAct::Restart, cx);
    }

    pub(super) fn session_changes_command(&self, act: ChangesAct) -> Option<Command> {
        let review = self.session_changes.review.as_ref()?;
        Some(Command::Changes(ChangesCommand {
            environment: review.env.clone(),
            session: review.session,
            act,
        }))
    }

    fn load_session_changes(&mut self, act: ChangesAct, cx: &mut Context<Self>) {
        let Some(command) = self.session_changes_command(act) else {
            return;
        };
        let request = self.runtime.client.next_request();
        if let Some(review) = self.session_changes.review.as_mut() {
            review.load = ReviewLoad::Reading;
            review.awaiting = Some(request);
        }
        let pending = self.runtime.client.send_as(request, command);
        cx.spawn(async move |this, cx| {
            let Ok(Reply::Refused { code, message }) = pending.await else {
                return;
            };
            this.update(cx, |shell, cx| {
                if let Some(review) = shell.session_changes.review.as_mut() {
                    if review.awaiting == Some(request) {
                        review.awaiting = None;
                        review.load = ReviewLoad::Failed(message.clone());
                    }
                }
                shell.toast(toast_kind(code), &message, cx);
            })
            .unwrap_or_default();
        })
        .detach();
        cx.notify();
    }

    pub(super) fn session_changes_read(
        &mut self,
        read: SessionChangesRead,
        cx: &mut Context<Self>,
    ) {
        let Some(review) = self.session_changes.review.as_ref() else {
            return;
        };
        let current = review.env == read.environment
            && review.session == read.session
            && review.awaiting == Some(read.request);
        if !current {
            return;
        }
        let load = match read.read {
            ChangesRead::NoRepository => ReviewLoad::NoRepository,
            ChangesRead::Failed { message } => ReviewLoad::Failed(message),
            ChangesRead::Ready { files, .. } => self.show_session_files(files, cx),
            ChangesRead::Unknown => ReviewLoad::Reading,
        };
        if let Some(review) = self.session_changes.review.as_mut() {
            review.awaiting = None;
            review.load = load;
        }
    }

    fn show_session_files(
        &mut self,
        patches: Vec<FilePatch>,
        cx: &mut Context<Self>,
    ) -> ReviewLoad {
        let text: String = patches.iter().map(display_patch).collect();
        let files: Vec<ReviewedFile> = patches.into_iter().map(ReviewedFile::from).collect();
        let unchanged = self
            .session_changes
            .review
            .as_ref()
            .is_some_and(|review| review.shown == text);
        if unchanged {
            return ReviewLoad::Ready { files };
        }
        let shown = match parse_files(&text) {
            Ok(shown) => self.with_languages(shown),
            Err(error) => return ReviewLoad::Failed(error.to_string()),
        };
        let Some(review) = self.session_changes.review.as_mut() else {
            return ReviewLoad::Reading;
        };
        review.shown = text;
        review.diff.update(cx, |state, cx| {
            let known: HashSet<SharedString> = state
                .files()
                .iter()
                .map(|file| file.path().clone())
                .collect();
            let fresh: Vec<SharedString> = files
                .iter()
                .map(|file| file.path.clone())
                .filter(|path| !known.contains(path))
                .collect();
            state.set_files(shown, cx);
            state.set_files_collapsed(fresh, true, cx);
        });
        ReviewLoad::Ready { files }
    }

    fn toggle_session_reviewed(&mut self, prints: &[HunkFingerprint], cx: &mut Context<Self>) {
        let Some(review) = self.session_changes.review.as_ref() else {
            return;
        };
        let (env, session) = (review.env.clone(), review.session);
        let Some(changes) = self.session_changes_of(&env, session) else {
            return;
        };
        let hunks = prints.to_vec();
        let act = if changes.is_reviewed(prints) {
            ChangesAct::Unaccept { hunks }
        } else {
            ChangesAct::Accept { hunks }
        };
        self.runtime.client.post(Command::Changes(ChangesCommand {
            environment: env,
            session,
            act,
        }));
        cx.notify();
    }
}
