use a2ui_core::CreateSurfaceMessage;
use a2ui_gpui::{A2uiRuntime, SurfaceEvent, SurfaceView};
use gpui_kit::{AppContext as _, Context, Entity};
use krad_domain::{Prompt, TerminalId};
use krad_protocol::{Answer, ArtifactChanged, ArtifactCommand, ArtifactShown, Command};

use super::super::surface::ChatPlace;
use super::super::EnvironmentShell;
use super::loader::InlineOnly;
use super::{action_prompt, ArtifactLoad, ReadyArtifact, ShownArtifact, WrittenArtifact};

const NO_RENDERER: &str = "The artifact renderer could not start";
const UNREAD: &str = "The artifact could not be read";
const NOT_A_SURFACE: &str = "The artifact is not a surface this app can show";

impl EnvironmentShell {
    fn artifact_runtime(&mut self, cx: &mut Context<Self>) -> Option<Entity<A2uiRuntime>> {
        if let Some(runtime) = &self.artifacts.runtime {
            return Some(runtime.clone());
        }
        let loader = InlineOnly::shared()
            .inspect_err(|error| tracing::warn!(%error, "the artifact loader did not start"))
            .ok()?;
        let runtime = A2uiRuntime::with_default_catalogs(loader)
            .inspect_err(|error| tracing::warn!(%error, "the artifact renderer did not start"))
            .ok()?;
        let runtime = cx.new(|_| runtime);
        self.artifacts.runtime = Some(runtime.clone());
        Some(runtime)
    }

    pub(in crate::environment_shell) fn open_artifact(
        &mut self,
        place: &ChatPlace,
        chat: TerminalId,
        written: &WrittenArtifact,
        cx: &mut Context<Self>,
    ) {
        self.artifacts.shown = Some(ShownArtifact {
            place: place.clone(),
            chat,
            artifact: written.artifact.clone(),
            asked: Some(written.version),
            load: ArtifactLoad::Reading,
        });
        self.read_shown_artifact(cx);
        cx.notify();
    }

    pub(super) fn show_artifact_version(&mut self, version: u64, cx: &mut Context<Self>) {
        let Some(shown) = self.artifacts.shown.as_mut() else {
            return;
        };
        shown.asked = Some(version);
        self.read_shown_artifact(cx);
    }

    pub(super) fn close_artifact(&mut self, cx: &mut Context<Self>) {
        self.artifacts.shown = None;
        cx.notify();
    }

    pub(in crate::environment_shell) fn artifact_changed(
        &mut self,
        changed: &ArtifactChanged,
        cx: &mut Context<Self>,
    ) {
        self.note_written_artifact(changed);
        let Some(shown) = self.artifacts.shown.as_mut() else {
            return;
        };
        if shown.artifact != changed.artifact {
            return;
        }
        shown.asked = None;
        self.read_shown_artifact(cx);
    }

    fn note_written_artifact(&mut self, changed: &ArtifactChanged) {
        let Some(chat) = &changed.chat else {
            return;
        };
        let place = ChatPlace::here(&chat.environment);
        let Some(view) = self
            .live_mut(&place)
            .and_then(|live| live.chats.get_mut(&chat.terminal))
        else {
            return;
        };
        let at = view.chat.messages.len().saturating_sub(1);
        let written = WrittenArtifact {
            artifact: changed.artifact.clone(),
            version: changed.version,
        };
        view.written_artifacts.push((at, written));
        view.thread.remeasure();
    }

    fn read_shown_artifact(&mut self, cx: &mut Context<Self>) {
        let Some(shown) = &self.artifacts.shown else {
            return;
        };
        let read = Command::Artifact(ArtifactCommand::Read {
            artifact: shown.artifact.clone(),
            version: shown.asked,
        });
        let answer = self.ask_at(&shown.place, read, cx);
        let artifact = shown.artifact.clone();
        cx.spawn(async move |this, cx| {
            let answer = answer.await;
            this.update(cx, |shell, cx| {
                let still_shown = shell
                    .artifacts
                    .shown
                    .as_ref()
                    .is_some_and(|shown| shown.artifact == artifact);
                if !still_shown {
                    return;
                }
                let load = match answer {
                    Ok(Answer::Artifact(shown)) => shell.paint_artifact(*shown, cx),
                    Ok(Answer::Failed { message, .. }) => ArtifactLoad::Failed(message),
                    Ok(_) | Err(_) => ArtifactLoad::Failed(UNREAD.to_owned()),
                };
                if let Some(shown) = shell.artifacts.shown.as_mut() {
                    shown.load = load;
                }
                cx.notify();
            })
            .unwrap_or_default();
        })
        .detach();
    }

    fn paint_artifact(&mut self, read: ArtifactShown, cx: &mut Context<Self>) -> ArtifactLoad {
        let Some(runtime) = self.artifact_runtime(cx) else {
            return ArtifactLoad::Failed(NO_RENDERER.to_owned());
        };
        let Ok(snapshot) = serde_json::from_value::<CreateSurfaceMessage>(read.snapshot) else {
            return ArtifactLoad::Failed(NOT_A_SURFACE.to_owned());
        };
        let surface_id = snapshot.create_surface.surface_id.clone();
        let restored = runtime.update(cx, |runtime, cx| runtime.restore_snapshot(&snapshot, cx));
        if let Err(errors) = restored {
            let message = errors
                .first()
                .map_or_else(|| NOT_A_SURFACE.to_owned(), |error| error.message.clone());
            return ArtifactLoad::Failed(message);
        }
        let surface = cx.new(|cx| SurfaceView::new(runtime, surface_id, cx));
        let version = read.version;
        let artifact = read.artifact.clone();
        let actions = cx.subscribe(&surface, move |shell, _, event, _| {
            let SurfaceEvent::Action(action) = event else {
                return;
            };
            let Some(shown) = &shell.artifacts.shown else {
                return;
            };
            let text = action_prompt(&artifact, version, action);
            shell.send_prompt(&shown.place, shown.chat, Prompt::new(&text, Vec::new()));
        });
        ArtifactLoad::Ready(ReadyArtifact {
            title: read.title,
            version,
            versions: read.versions,
            surface,
            _actions: actions,
        })
    }
}
