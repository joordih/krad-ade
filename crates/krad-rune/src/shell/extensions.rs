mod keys;
pub(super) mod popover;
pub(crate) mod toasts;

use super::{Load, Menu, Model};
use crate::features::extension_view::{self, SlideInput};
use crate::features::palette;
use crate::features::settings::ProgramAsk;
use crate::runtime::extensions::{Button, Effect, ItemId, Place, SlotKey, Status, World};
use crate::ui::plain_text::plain_title;
use crate::ui::{self, INK, SECONDARY, SELECTED};
use crate::{Page, State};
use krad_domain::{EnvironmentName, ExtensionId, Host, Switch};
use krad_extensions::api::manifest::TitlebarSide;
use krad_extensions::api::protocol::{FilePosition, GroupInfo};
use krad_extensions::api::view::ViewEvent;
use krad_extensions::api::NodeKey;
use rune::{el, icon, row, El, Tx};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MAX_BUTTONS: usize = 6;
const BUTTON_HEIGHT: f32 = 32.;
const LOG_REFRESH: Duration = Duration::from_secs(1);
const NO_COMMAND_SHORTCUT: &str = "";
const NOT_IN_A_PROJECT: &str = "the file is not in an open project";
const OTHER_WORKSPACE: &str = "that workspace is not the one on screen";

#[derive(Default)]
pub(super) struct Buttons {
    pub(super) left: Vec<Button>,
    pub(super) right: Vec<Button>,
}

impl Buttons {
    pub(super) fn count(&self) -> usize {
        self.left.len() + self.right.len()
    }

    fn has(&self, key: &str) -> bool {
        let mut buttons = self.left.iter().chain(&self.right);
        buttons.any(|button| button.key == key)
    }
}

fn group_info(group: &crate::runtime::profile::Group) -> Option<GroupInfo> {
    Some(GroupInfo {
        id: group.id?.as_u64().to_string(),
        name: group.name.clone(),
        root: group.root.clone(),
    })
}

fn line_of(position: FilePosition) -> usize {
    usize::try_from(position.line)
        .unwrap_or(usize::MAX)
        .saturating_add(1)
}

impl Model {
    fn active_file(&self) -> Option<PathBuf> {
        match self.page {
            Page::Editor => Some(
                self.editor
                    .project_root()
                    .join(self.editor.selected_path()?),
            ),
            Page::Session => {
                let path = self.session_file.document_path(&self.drafts)?;
                Some(self.group()?.root.join(path))
            }
            _ => None,
        }
    }

    fn extension_world(&self) -> World {
        let Load::Ready(profile) = &self.profile else {
            return World::default();
        };
        let places = profile.environments.iter().filter_map(|env| {
            let host = if env.local {
                Host::Local
            } else {
                let host = self.bridge.workspace_host(&env.id);
                (!host.is_local()).then(|| host.clone())?
            };
            Some(Place {
                name: EnvironmentName::new(env.id.clone()),
                title: env.name.clone(),
                is_ready: env.local || (host.is_remote_shell() && self.ssh_ready(env)),
                host,
                groups: env.groups.iter().filter_map(group_info).collect(),
            })
        });
        World {
            active: self
                .environment()
                .map(|env| EnvironmentName::new(env.id.clone())),
            places: places.collect(),
            active_file: self.active_file(),
        }
    }

    pub(super) fn poll_extension_programs(&mut self, saved: &[PathBuf], tx: &mut Tx) -> bool {
        let now = Instant::now();
        let is_faded = self.extension_toasts.poll(now, tx);
        if self.bridge.read_only() {
            self.extensions.stop_all();
            return self.apply_extension_effects(now, tx) | is_faded;
        }
        let Some(dir) = self.bridge.profile_dir.clone() else {
            return is_faded;
        };
        self.extensions.settle(&dir, self.bridge.waker());
        for change in self.bridge.take_extension_changes() {
            self.extensions.change(change);
        }
        let is_shown = self.sync_program_settings(tx);
        if self.extensions.is_idle() {
            return is_faded | is_shown;
        }
        let world = self.extension_world();
        let bridge = &self.bridge;
        let changed = self.extensions.poll(now, world, &|place| {
            bridge.reach_host(&place.name, &place.host)
        });
        for path in saved {
            self.extensions.file_saved(path);
        }
        if let Some(due) = self.extensions.due(now) {
            tx.wake_after(due);
        }
        self.apply_extension_effects(now, tx) | changed | is_faded | is_shown
    }

    fn sync_program_settings(&mut self, tx: &mut Tx) -> bool {
        let Load::Ready(settings) = &mut self.settings else {
            return false;
        };
        if let Some(values) = settings.take_extension_values() {
            self.extensions.replace_values(values);
        }
        match settings.take_program_ask() {
            Some(ProgramAsk::Retry(id)) => self.extensions.retry(&id),
            Some(ProgramAsk::InstallRuntime(id)) => self.extensions.install_runtime(&id),
            None => {}
        }
        let managed: Option<ExtensionId> = settings
            .managed_extension()
            .filter(|_| self.page == Page::Settings);
        let status = managed.map(|id| Status {
            shortcuts: keys::notes(&self.extensions, &id, tx.key_platform()),
            ..self.extensions.status(&id)
        });
        if status.is_some() {
            tx.wake_after(LOG_REFRESH);
        }
        settings.show_program(status)
    }

    fn apply_extension_effects(&mut self, now: Instant, tx: &mut Tx) -> bool {
        let effects = self.extensions.take_effects();
        let changed = !effects.is_empty();
        for effect in effects {
            match effect {
                Effect::Toast {
                    extension,
                    tone,
                    message,
                } => {
                    self.extension_toasts.show(&extension, tone, &message, now);
                }
                Effect::Progress {
                    key,
                    extension,
                    params,
                } => self.extension_toasts.track(key, &extension, params),
                Effect::Stopped(key) => self.extension_toasts.forget(&key),
                Effect::ViewOpened => {
                    self.menu = Menu::Closed;
                    tx.focus(popover::KEY, false);
                }
                Effect::OpenFile {
                    key,
                    call,
                    path,
                    position,
                } => {
                    let opened = self.open_extension_file(&key, &path, position);
                    self.extensions.answer_open(&key, call, opened);
                }
                Effect::WatchCodeHosts(watch) => {
                    let watch = if watch { Switch::On } else { Switch::Off };
                    self.bridge.watch_code_hosts(watch);
                }
            }
        }
        changed
    }

    fn open_extension_file(
        &mut self,
        key: &SlotKey,
        path: &Path,
        position: Option<FilePosition>,
    ) -> Result<(), &'static str> {
        let env = self.environment().ok_or(NOT_IN_A_PROJECT)?;
        if key
            .environment
            .as_ref()
            .is_some_and(|own| own.as_str() != env.id)
        {
            return Err(OTHER_WORKSPACE);
        }
        let (index, root, relative) = env
            .groups
            .iter()
            .enumerate()
            .filter_map(|(index, group)| {
                let relative = path.strip_prefix(&group.root).ok()?;
                Some((index, group.root.clone(), relative.to_owned()))
            })
            .max_by_key(|(_, root, _)| root.components().count())
            .ok_or(NOT_IN_A_PROJECT)?;
        let is_plain = relative
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)));
        let is_other_remote_project = !env.local && self.group != index;
        if !is_plain || relative.as_os_str().is_empty() || is_other_remote_project {
            return Err(NOT_IN_A_PROJECT);
        }
        if self.group != index {
            self.select_group(index);
        }
        if self
            .project_files()
            .is_none_or(|(project, _)| project.root != root)
        {
            return Err(NOT_IN_A_PROJECT);
        }
        self.navigate(Page::Editor);
        self.editor
            .open_project_line(&root, relative, position.map(line_of), &self.drafts);
        Ok(())
    }

    pub(super) fn extension_controls(&mut self, palette: &mut palette::Model) {
        self.extension_commands = self.extensions.commands();
        for (index, command) in self.extension_commands.iter().enumerate() {
            palette.add_control(
                &plain_title(&command.title),
                &plain_title(&command.extension),
                NO_COMMAND_SHORTCUT,
                palette::Outcome::Extension(index),
            );
        }
    }

    pub(super) fn run_palette_extension(&mut self, index: usize) {
        if let Some(chosen) = self.extension_commands.get(index) {
            self.run_extension_command(chosen.command.clone());
        }
    }

    fn run_extension_command(&mut self, command: krad_extensions::api::QualifiedCommand) {
        if let Err(reason) = self.extensions.run_command(command, None) {
            tracing::debug!(reason, "extension command not run");
        }
    }

    fn press_extension_button(&mut self, id: &ItemId) {
        if let Err(reason) = self.extensions.press(id) {
            tracing::debug!(reason, "extension button not pressed");
        }
    }

    pub(crate) fn send_extension_event(&self, event: ViewEvent) {
        self.extensions.send_view_event(event);
    }

    pub(crate) fn slide_extension(&mut self, node: &NodeKey, input: SlideInput, tx: &mut Tx) {
        let now = Instant::now();
        self.extensions.slide(node, input, now);
        if let Some(due) = self.extensions.due(now) {
            tx.wake_after(due);
        }
        tx.live_only();
    }

    pub(super) fn extension_buttons(&self) -> Buttons {
        let mut left = self.extensions.buttons(TitlebarSide::Left);
        let mut right = self.extensions.buttons(TitlebarSide::Right);
        left.truncate(MAX_BUTTONS);
        right.truncate(MAX_BUTTONS - left.len());
        Buttons { left, right }
    }

    pub(crate) fn stop_extensions(&mut self) -> Vec<crate::runtime::extensions::Program> {
        self.extensions.shut_down()
    }
}

pub(super) fn button(button: &Button, size: f32) -> El {
    let title = plain_title(&button.title);
    let id = button.id.clone();
    let is_lit = button.is_active || button.is_open;
    let color = if is_lit { INK } else { SECONDARY };
    let shown = el()
        .key(button.key.clone())
        .label(title.clone())
        .help(title)
        .role("button")
        .checked(button.is_active)
        .expanded(button.is_open)
        .focusable(true)
        .press_on_return()
        .size(size, BUTTON_HEIGHT)
        .center()
        .radius(6.)
        .child(icon(extension_view::shape(button.icon), 16.).color(ui::theme::color(color)))
        .on_press(move |s: &mut State| s.home.press_extension_button(&id));
    if is_lit {
        shown.fill(ui::theme::color(SELECTED))
    } else {
        shown.hover_fill(ui::theme::overlay(0xffff_ff0f))
    }
}

pub(super) fn group(buttons: &[Button], size: f32, gap: f32) -> Option<El> {
    if buttons.is_empty() {
        return None;
    }
    let mut group = row().gap(gap);
    for shown in buttons {
        group = group.child(button(shown, size));
    }
    Some(group)
}
