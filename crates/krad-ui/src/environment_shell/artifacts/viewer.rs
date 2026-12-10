use a2ui_core::{CreateSurfaceMessage, ResourceLoader};
use a2ui_gpui::{A2uiRuntime, SurfaceEvent, SurfaceView};
use gpui_kit::{AppContext as _, Context, Entity, SharedString};
use krad_domain::{ArtifactTab, NodeEdit, NodeField, Prompt, TerminalId};
use krad_protocol::{Answer, ArtifactChanged, ArtifactCommand, ArtifactShown, Command};
use std::sync::Arc;

use super::super::surface::ChatPlace;
use super::super::EnvironmentShell;
use super::loader::{AllowedHosts, ArtifactLoader};
use super::{
    action_prompt, already_showing, delete_surface_messages, plan_artifact_tabs, retitles,
    stale_artifacts, wants_the_newest, ArtifactKey, ArtifactLoad, ArtifactVersion, ReadyArtifact,
    ShownArtifact,
};

const NO_RENDERER: &str = "The artifact renderer could not start";
const UNREAD: &str = "The artifact could not be read";
const NOT_A_SURFACE: &str = "The artifact is not a surface this app can show";
const RESET_FAILED: &str = "The artifact renderer could not be reset";

fn new_runtime(
    cx: &mut Context<EnvironmentShell>,
    allowed: AllowedHosts,
) -> Option<(Entity<A2uiRuntime>, Arc<ArtifactLoader>)> {
    let loader = ArtifactLoader::new(allowed)
        .inspect_err(|error| tracing::warn!(%error, "the artifact loader did not start"))
        .ok()?;
    let runtime =
        A2uiRuntime::with_default_catalogs(Arc::clone(&loader) as Arc<dyn ResourceLoader>)
            .inspect_err(|error| tracing::warn!(%error, "the artifact renderer did not start"))
            .ok()?;
    Some((cx.new(|_| runtime), loader))
}

fn clear_surfaces(runtime: &mut A2uiRuntime, cx: &mut Context<A2uiRuntime>) -> bool {
    let Ok(messages) = delete_surface_messages(&runtime.surface_ids()) else {
        return false;
    };
    messages.is_empty() || runtime.apply_messages_json(&messages, cx).is_ok()
}

impl EnvironmentShell {
    fn tab_runtime(
        &mut self,
        key: &ArtifactKey,
        cx: &mut Context<Self>,
    ) -> Option<(Entity<A2uiRuntime>, Arc<ArtifactLoader>)> {
        if let Some(shown) = self.artifacts.shown.get(key) {
            if let (Some(runtime), Some(loader)) = (shown.runtime.clone(), shown.loader.clone()) {
                return Some((runtime, loader));
            }
        }
        let allowed = self.artifacts.allowed_hosts();
        let (runtime, loader) = new_runtime(cx, allowed)?;
        let shown = self.artifacts.shown.get_mut(key)?;
        shown.runtime = Some(runtime.clone());
        shown.loader = Some(Arc::clone(&loader));
        Some((runtime, loader))
    }

    pub(in crate::environment_shell) fn open_artifact(
        &mut self,
        place: &ChatPlace,
        chat: TerminalId,
        written: &ArtifactVersion,
        title: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(environment) = place.local().cloned() else {
            self.show_written(&ArtifactKey::new(place, chat), place, chat, written, cx);
            return;
        };
        let group = self
            .envs
            .get(&environment)
            .and_then(|live| live.data.nodes.iter().find(|node| node.id == chat))
            .and_then(|node| node.group);
        let opened = NodeEdit::OpenArtifactTab {
            group,
            tab: ArtifactTab {
                chat,
                artifact: written.artifact.clone(),
            },
            title: title.to_owned(),
        };
        let Some(terminal) = self.edit_environment(&environment, opened, cx).opened() else {
            return;
        };
        if let Some(live) = self.envs.get_mut(&environment) {
            live.focused = Some(terminal);
        }
        self.save_view();
        let key = ArtifactKey::new(place, terminal);
        self.show_written(&key, place, chat, written, cx);
    }

    fn show_written(
        &mut self,
        key: &ArtifactKey,
        place: &ChatPlace,
        chat: TerminalId,
        written: &ArtifactVersion,
        cx: &mut Context<Self>,
    ) {
        let shown = self.artifacts.shown.get(key);
        let already_shown = shown.is_some_and(|shown| already_showing(shown, written));
        let same_artifact = shown.is_some_and(|shown| shown.artifact == written.artifact);
        match (already_shown, same_artifact) {
            (true, _) => {}
            (false, true) => self.reload_artifact(key, Some(written.version), cx),
            (false, false) => {
                self.artifacts.shown.insert(
                    key.clone(),
                    ShownArtifact::new(
                        place,
                        chat,
                        written.artifact.clone(),
                        Some(written.version),
                    ),
                );
                self.spawn_artifact_read(key, cx);
            }
        }
        cx.notify();
    }

    pub(in crate::environment_shell) fn sync_artifact_tabs(&mut self, cx: &mut Context<Self>) {
        let mut plans = Vec::new();
        for (environment, live) in &self.envs {
            let place = ChatPlace::here(environment);
            let plan = plan_artifact_tabs(&place, &live.data.nodes, &self.artifacts.shown);
            if !plan.is_empty() {
                plans.push(plan);
            }
        }
        for plan in plans {
            for key in plan.drop {
                self.artifacts.shown.remove(&key);
            }
            for (key, tab) in plan.adopt {
                self.adopt_artifact_tab(&key, &tab, cx);
            }
        }
        let shown = self.shown_hosted_artifact_key();
        let stale = stale_artifacts(
            &self.artifacts.shown,
            |environment| self.envs.contains_key(environment),
            shown.as_ref(),
        );
        for key in stale {
            self.artifacts.shown.remove(&key);
        }
    }

    fn adopt_artifact_tab(&mut self, key: &ArtifactKey, tab: &ArtifactTab, cx: &mut Context<Self>) {
        self.artifacts.shown.insert(
            key.clone(),
            ShownArtifact::new(&key.place, tab.chat, tab.artifact.clone(), None),
        );
        self.spawn_artifact_read(key, cx);
    }

    pub(in crate::environment_shell) fn artifact_changed(
        &mut self,
        changed: &ArtifactChanged,
        cx: &mut Context<Self>,
    ) {
        let keys: Vec<ArtifactKey> = self
            .envs
            .iter()
            .flat_map(|(environment, live)| {
                live.data
                    .nodes
                    .iter()
                    .filter(|node| {
                        node.artifact
                            .as_ref()
                            .is_some_and(|tab| tab.artifact == changed.artifact)
                    })
                    .map(move |node| ArtifactKey::new(&ChatPlace::here(environment), node.id))
            })
            .collect();
        for key in keys {
            let latest = self
                .artifacts
                .shown
                .get(&key)
                .is_some_and(|shown| wants_the_newest(&shown.load));
            if latest {
                self.reload_artifact(&key, None, cx);
            }
        }
    }

    pub(in crate::environment_shell) fn show_artifact_version(
        &mut self,
        key: &ArtifactKey,
        version: u64,
        cx: &mut Context<Self>,
    ) {
        self.reload_artifact(key, Some(version), cx);
    }

    pub(super) fn reload_artifact(
        &mut self,
        key: &ArtifactKey,
        asked: Option<u64>,
        cx: &mut Context<Self>,
    ) {
        let Some(shown) = self.artifacts.shown.get_mut(key) else {
            return;
        };
        shown.asked = asked;
        shown.load = ArtifactLoad::Reading;
        self.spawn_artifact_read(key, cx);
        cx.notify();
    }

    fn spawn_artifact_read(&self, key: &ArtifactKey, cx: &mut Context<Self>) {
        let Some((place, artifact, asked, chat)) = self.artifacts.shown.get(key).map(|shown| {
            (
                shown.place.clone(),
                shown.artifact.clone(),
                shown.asked,
                shown.chat,
            )
        }) else {
            return;
        };
        let read = Command::Artifact(ArtifactCommand::Read {
            artifact: artifact.clone(),
            version: asked,
            chat: Some(place.chat(chat)),
        });
        let answer = self.ask_at(&place, read, cx);
        let guard = key.clone();
        cx.spawn(async move |this, cx| {
            let answer = answer.await;
            this.update(cx, |shell, cx| {
                let current = shell
                    .artifacts
                    .shown
                    .get(&guard)
                    .is_some_and(|shown| shown.artifact == artifact && shown.asked == asked);
                if !current {
                    return;
                }
                let load = match answer {
                    Ok(Answer::Artifact(shown)) => {
                        let shown = *shown;
                        shell.retitle_artifact_tab(&guard, &shown.title, cx);
                        shell.paint_artifact(guard.clone(), shown, cx)
                    }
                    Ok(Answer::Failed { message, .. }) => ArtifactLoad::Failed(message),
                    Ok(_) | Err(_) => ArtifactLoad::Failed(UNREAD.to_owned()),
                };
                if let Some(shown) = shell.artifacts.shown.get_mut(&guard) {
                    shown.load = load;
                }
                cx.notify();
            })
            .unwrap_or_default();
        })
        .detach();
    }

    fn retitle_artifact_tab(&mut self, key: &ArtifactKey, title: &str, cx: &mut Context<Self>) {
        let Some(environment) = key.place.local().cloned() else {
            return;
        };
        let Some(node_title) = self
            .envs
            .get(&environment)
            .and_then(|live| live.data.nodes.iter().find(|node| node.id == key.terminal))
            .map(|node| node.title.clone())
        else {
            return;
        };
        if !retitles(&node_title, title) {
            return;
        }
        self.set_node(
            &environment,
            key.terminal,
            NodeField::Title(title.to_owned()),
            cx,
        );
    }

    fn paint_artifact(
        &mut self,
        key: ArtifactKey,
        read: ArtifactShown,
        cx: &mut Context<Self>,
    ) -> ArtifactLoad {
        let ArtifactShown {
            artifact,
            title,
            description,
            version,
            versions,
            images,
            snapshot,
        } = read;
        let Some((runtime, loader)) = self.tab_runtime(&key, cx) else {
            return ArtifactLoad::Failed(NO_RENDERER.to_owned());
        };
        let Ok(snapshot) = serde_json::from_value::<CreateSurfaceMessage>(snapshot) else {
            return ArtifactLoad::Failed(NOT_A_SURFACE.to_owned());
        };
        let surface_id = snapshot.create_surface.surface_id.clone();
        if !runtime.update(cx, clear_surfaces) {
            return ArtifactLoad::Failed(RESET_FAILED.to_owned());
        }
        loader.hold(images);
        let restored = runtime.update(cx, |runtime, cx| runtime.restore_snapshot(&snapshot, cx));
        if let Err(errors) = restored {
            let message = errors
                .first()
                .map_or_else(|| NOT_A_SURFACE.to_owned(), |error| error.message.clone());
            return ArtifactLoad::Failed(message);
        }
        let surface = cx.new(|cx| SurfaceView::new(runtime, surface_id, cx));
        let actions = cx.subscribe(&surface, move |shell, _, event, _| {
            let SurfaceEvent::Action(action) = event else {
                return;
            };
            let Some((place, chat)) = shell
                .artifacts
                .shown
                .get(&key)
                .map(|shown| (shown.place.clone(), shown.chat))
            else {
                return;
            };
            let text = action_prompt(&artifact, version, action);
            shell.send_prompt(&place, chat, Prompt::new(&text, Vec::new()));
        });
        ArtifactLoad::Ready(ReadyArtifact {
            title: SharedString::from(title),
            description: description.map(SharedString::from),
            version,
            versions,
            surface,
            _actions: actions,
        })
    }
}
