pub(super) mod edits;
mod keys;
pub(super) mod menu;
pub(super) mod menus;
pub(super) mod page;
pub(super) mod popover;
pub(super) mod terminals;
pub(crate) mod toasts;

use super::{workspace::machines, Load, Menu, Model};
use crate::features::editor::UtilityTab;
use crate::features::extension_view::{self, OpenId, SlideInput, Slot, View, ViewInput};
use crate::features::palette;
use crate::features::settings::ProgramAsk;
use crate::runtime::extensions::{
    Button, Dock, Effect, ItemId, Place, SessionPlace, SlotKey, Status, TabPlace, World,
};
use crate::runtime::profile::Environment;
use crate::ui::plain_text::plain_title;
use crate::ui::{self, INK, SECONDARY, SELECTED};
use crate::{Page, State};
use krad_domain::{EnvironmentName, ExtensionId, Host, NodeKind, Switch, TerminalId};
use krad_extensions::api::manifest::TitlebarSide;
use krad_extensions::api::protocol::{FilePosition, GroupInfo};
use krad_extensions::api::{NodeKey, ViewId};
use rune::{el, icon, row, El, SecretInput, TextEdit, Tx};
use std::ops::Range;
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

fn tabs(env: &Environment) -> Vec<TabPlace> {
    let sessions = env.groups.iter().flat_map(|group| &group.sessions);
    let panes = sessions.flat_map(|session| &session.panes);
    panes
        .filter_map(|pane| {
            Some(TabPlace {
                terminal: pane.id,
                tab: pane.extension.as_deref()?.clone(),
                title: pane.title.clone(),
            })
        })
        .collect()
}

fn terminals(env: &Environment) -> Vec<TerminalId> {
    let sessions = env.groups.iter().flat_map(|group| &group.sessions);
    let panes = sessions.flat_map(|session| &session.panes);
    panes
        .filter(|pane| pane.kind == NodeKind::Terminal)
        .map(|pane| pane.id)
        .collect()
}

fn sessions(env: &Environment) -> Vec<SessionPlace> {
    let sessions = env.groups.iter().flat_map(|group| {
        let sessions = group.sessions.iter();
        sessions.map(|session| (session, &group.root))
    });
    sessions
        .map(|(session, root)| SessionPlace {
            session: session.id,
            panes: session.panes.iter().map(|pane| pane.id).collect(),
            root: root.clone(),
        })
        .collect()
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
                tabs: tabs(env),
                terminals: terminals(env),
                sessions: sessions(env),
                shown: env.extension_views.clone(),
            })
        });
        World {
            active: self
                .environment()
                .map(|env| EnvironmentName::new(env.id.clone())),
            active_root: self.group().map(|group| group.root.clone()),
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
        let is_answered = self.apply_extension_effects(now, tx);
        let world = self.extension_world();
        if self.page != Page::Extension && self.extensions.is_on(world.active.as_ref()) {
            self.extensions.hide_docked(Dock::Sidebar);
        }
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
        let is_applied = self.apply_extension_effects(now, tx) | is_answered;
        self.detail
            .keep_extension(self.extensions.docked_view(Dock::SidePanel).is_some());
        self.editor
            .offer_extensions(self.extensions.dock_items(Dock::Utilities));
        if self.page == Page::Extension && self.extensions.docked_view(Dock::Sidebar).is_none() {
            self.navigate(Page::Session);
        }
        let is_opened = self.poll_extension_terminals(tx);
        self.poll_extension_edits(now, tx) | is_opened | is_applied | changed | is_faded | is_shown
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
                Effect::ShowDocked(dock, environment) => {
                    if self.extensions.is_on(Some(&environment)) {
                        self.show_extension_dock(dock);
                    }
                }
                Effect::OpenTab {
                    environment,
                    tab,
                    title,
                } => self.open_extension_tab(environment, tab, title),
                Effect::ShowTab {
                    environment,
                    terminal,
                } => {
                    self.show_extension_tab(&environment, terminal);
                }
                Effect::CloseTab {
                    environment,
                    terminal,
                } => self.close_extension_tab(environment, terminal),
                Effect::RememberViews { environment, shown } => {
                    self.remember_extension_views(environment, shown);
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
                Effect::OpenTerminal {
                    handle,
                    request,
                    spot,
                } => self.open_extension_terminal(handle, *request, spot),
                Effect::WriteTerminal {
                    environment,
                    terminal,
                    text,
                } => self
                    .bridge
                    .write_extension_terminal(environment, terminal, text),
                Effect::Ask { question, spec } => {
                    if let Some(listener) = self.extensions.listener(question) {
                        self.bridge.ask_for_extension(spec, listener);
                    }
                }
                Effect::HandChannel {
                    environment,
                    channel,
                } => self.bridge.hand_machine_channel(environment, channel),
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
        self.extension_machines = self.machine_kinds();
        for (index, kind) in self.extension_machines.iter().enumerate() {
            palette.add_control(
                &machines::title(kind),
                &machines::detail(kind),
                NO_COMMAND_SHORTCUT,
                palette::Outcome::NewMachine(index),
            );
        }
    }

    pub(super) fn choose_palette_machine(&mut self, index: usize, tx: &mut Tx) {
        if let Some(kind) = self.extension_machines.get(index).cloned() {
            self.choose_machine(kind, tx);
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

    pub(crate) fn show_extension_dock(&mut self, dock: Dock) {
        match dock {
            Dock::Sidebar => self.navigate(Page::Extension),
            Dock::SidePanel => {
                if self.page != Page::Session {
                    self.navigate(Page::Session);
                }
                self.detail.show_extension();
            }
            Dock::Utilities => {
                if self.page != Page::Editor {
                    self.navigate(Page::Editor);
                }
                self.editor.set_utility_tab(UtilityTab::Extension);
            }
        }
    }

    pub(crate) fn close_extension_aside(&mut self) {
        self.extensions.hide_docked(Dock::SidePanel);
    }

    pub(crate) fn press_extension_item(&mut self, extension: &ExtensionId, view: &ViewId) {
        if let Err(reason) = self.extensions.press_item(extension, view) {
            tracing::debug!(reason, "extension view not opened");
        }
    }

    pub(crate) fn extension_view(&self, id: OpenId) -> Option<&View> {
        self.extensions.view(id)
    }

    pub(crate) fn extension_input(&mut self, id: OpenId, input: ViewInput, _: &mut Tx) {
        self.extensions.take_input(id, input);
    }

    pub(crate) fn extension_typed(&mut self, id: OpenId) {
        self.extensions.typed(id);
    }

    pub(crate) fn extension_text(&mut self, id: OpenId, slot: &Slot) -> Option<&mut TextEdit> {
        self.extensions.text_field(id, slot)
    }

    pub(crate) fn extension_secret(&mut self, id: OpenId, slot: &Slot) -> Option<&mut SecretInput> {
        self.extensions.secret_field(id, slot)
    }

    pub(crate) fn look_at_extension_rows(
        &mut self,
        id: OpenId,
        node: &NodeKey,
        on_screen: Range<u32>,
    ) {
        self.extensions.look_at_rows(id, node, on_screen);
    }

    pub(crate) fn slide_extension(
        &mut self,
        id: OpenId,
        node: &NodeKey,
        input: SlideInput,
        tx: &mut Tx,
    ) {
        let now = Instant::now();
        self.extensions.slide(id, node, input, now);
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
