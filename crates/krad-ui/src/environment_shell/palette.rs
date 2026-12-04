use gpui_kit::component::command::{Command, CommandGroup, CommandItem};
use gpui_kit::component::IndexPath;
use gpui_kit::{
    div, px, AnyElement, App, Context, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Styled, WeakEntity, Window,
};
use krad_domain::{AgentPreset, ChatHit, EnvironmentName, FileOpening, ProjectTask, TerminalId};
use std::path::PathBuf;

mod chat_hits;
mod files;
mod row;
mod tasks;

use chat_hits::chat_hits_group;
use files::file_group;
use row::{command_row, palette_footer, Glyph};
use tasks::task_group;

use super::extensions::{ExtensionPick, PaletteEntry};
use super::notes_view::{note_line_label, NoteLine};
use super::EnvironmentShell;
use crate::app_commands::{AppCommand, CommandCategory, APP_COMMANDS};
use crate::components::floating::{backdrop_fade, dialog_backdrop, dialog_enter, floating_frame};
use crate::components::{harness_icon, IconName};
use crate::theme::{Palette, FLOATING_RADIUS};

pub(super) const PALETTE_W: f32 = 620.0;
pub(super) const PALETTE_TOP: f32 = 120.0;
const PALETTE_BACKDROP_ID: &str = "palette-backdrop";
const PALETTE_MOTION_ID: &str = "palette-enter";

const PALETTE_SECTION_FILES: usize = 0;
const PALETTE_SECTION_NEW: usize = 1;
const PALETTE_SECTION_ENV: usize = 2;
const PALETTE_SECTION_GROUPS: usize = 3;
const PALETTE_SECTION_VIEW: usize = 4;
const PALETTE_SECTION_NOTES: usize = 5;
const PALETTE_SECTION_NOTE_LINES: usize = 6;
const PALETTE_SECTION_CHAT_HITS: usize = 7;
const PALETTE_SECTION_EXTENSIONS: usize = 8;
const PALETTE_SECTION_TASKS: usize = 9;
const PALETTE_GROUP_EXTENSIONS: &str = "Extensions";
const PALETTE_GROUP_NEW: &str = "New terminal in the selected group";
const PALETTE_GROUP_ENV: &str = "Environments";
const PALETTE_GROUP_GROUPS: &str = "Groups and git";
const PALETTE_GROUP_VIEW: &str = "View";
const PALETTE_GROUP_NOTES: &str = "Notes";
const PALETTE_GROUP_NOTE_LINES: &str = "In notes";
const NOTE_SUFFIX: &str = ".md";
const PALETTE_PLACEHOLDER: &str = "Search files, commands, tasks, notes, chats and environments…";
const NOTE_GLYPH: Glyph = (IconName::Note, None);
const NOTE_LINE_GLYPH: Glyph = (IconName::Search, None);

#[derive(Clone, Debug)]
enum PaletteCmd {
    NewTerminal(AgentPreset),
    Goto(EnvironmentName),
    App(&'static AppCommand),
    OpenNote(String, Option<u32>),
    OpenFile(PathBuf),
    Extension(ExtensionPick),
    ChatHit(TerminalId, usize),
    RunTask(ProjectTask),
}

struct PaletteRows {
    files: Vec<PathBuf>,
    agents: Vec<AgentPreset>,
    envs: Vec<EnvironmentName>,
    notes: Vec<String>,
    note_lines: Vec<NoteLine>,
    extensions: Vec<PaletteEntry>,
    chat_hits: Vec<ChatHit>,
    tasks: Vec<ProjectTask>,
    commands: Vec<&'static AppCommand>,
}

fn app_row(command: &AppCommand) -> CommandItem {
    command_row(command.title, (command.glyph, None), Some(command.action()))
}

fn in_category<'a>(
    commands: &'a [&'static AppCommand],
    category: CommandCategory,
) -> impl Iterator<Item = &'static AppCommand> + 'a {
    commands
        .iter()
        .copied()
        .filter(move |command| command.category == category)
}

impl PaletteCmd {
    fn from_path(path: &IndexPath, rows: &PaletteRows) -> Option<Self> {
        let PaletteRows {
            files,
            agents,
            envs,
            notes,
            note_lines,
            extensions,
            chat_hits,
            tasks,
            commands,
        } = rows;
        for (index, hit) in chat_hits.iter().enumerate() {
            if path.eq_row(IndexPath::new(index).section(PALETTE_SECTION_CHAT_HITS)) {
                return Some(Self::ChatHit(hit.chat, hit.message));
            }
        }
        for (index, task) in tasks.iter().enumerate() {
            if path.eq_row(IndexPath::new(index).section(PALETTE_SECTION_TASKS)) {
                return Some(Self::RunTask(task.clone()));
            }
        }
        for (index, entry) in extensions.iter().enumerate() {
            if path.eq_row(IndexPath::new(index).section(PALETTE_SECTION_EXTENSIONS)) {
                return Some(Self::Extension(entry.pick.clone()));
            }
        }
        for (index, file) in files.iter().enumerate() {
            if path.eq_row(IndexPath::new(index).section(PALETTE_SECTION_FILES)) {
                return Some(Self::OpenFile(file.clone()));
            }
        }
        for (index, note) in notes.iter().enumerate() {
            if path.eq_row(IndexPath::new(index).section(PALETTE_SECTION_NOTES)) {
                return Some(Self::OpenNote(note.clone(), None));
            }
        }
        for (index, line) in note_lines.iter().enumerate() {
            if path.eq_row(IndexPath::new(index).section(PALETTE_SECTION_NOTE_LINES)) {
                return Some(Self::OpenNote(line.path.clone(), Some(line.line)));
            }
        }
        for (index, preset) in agents.iter().enumerate() {
            if path.eq_row(IndexPath::new(index).section(PALETTE_SECTION_NEW)) {
                return Some(Self::NewTerminal(*preset));
            }
        }
        for (index, name) in envs.iter().enumerate() {
            if path.eq_row(IndexPath::new(index).section(PALETTE_SECTION_ENV)) {
                return Some(Self::Goto(name.clone()));
            }
        }
        for (section, category) in [
            (PALETTE_SECTION_GROUPS, CommandCategory::GroupsAndGit),
            (PALETTE_SECTION_VIEW, CommandCategory::View),
        ] {
            for (index, command) in in_category(commands, category).enumerate() {
                if path.eq_row(IndexPath::new(index).section(section)) {
                    return Some(Self::App(command));
                }
            }
        }
        None
    }
}

impl EnvironmentShell {
    fn palette_commands(&self) -> Vec<&'static AppCommand> {
        let layout = &self.runtime.settings.sidebar;
        APP_COMMANDS
            .iter()
            .filter(|command| command.opens.is_none_or(|view| layout.shows_view(view)))
            .collect()
    }

    pub(super) fn toggle_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_open = !self.palette_open;
        if self.palette_open {
            self.palette_files.clear();
            self.refresh_chat_index(cx);
            self.detect_palette_tasks(cx);
            if let Some(palette) = &self.palette {
                palette.update(cx, |state, cx| {
                    state.set_query("", window, cx);
                    state.focus(window, cx);
                });
            }
        }
        cx.notify();
    }

    pub(super) fn dismiss_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette_open {
            self.palette_open = false;
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    fn apply_palette(&mut self, cmd: PaletteCmd, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_open = false;
        match cmd {
            PaletteCmd::NewTerminal(preset) => self.add_terminal(preset, cx),
            PaletteCmd::Goto(name) => self.switch_env(&name, cx),
            PaletteCmd::App(command) => {
                window.focus(&self.focus, cx);
                window.dispatch_action(command.action(), cx);
            }
            PaletteCmd::OpenFile(path) => self.open_file_tab(&path, FileOpening::Pinned, cx),
            PaletteCmd::OpenNote(path, line) => self.open_note_from_palette(&path, line, cx),
            PaletteCmd::Extension(pick) => self.apply_extension_pick(pick, cx),
            PaletteCmd::ChatHit(id, message) => self.open_chat_hit_menu(id, message, window, cx),
            PaletteCmd::RunTask(task) => self.run_project_task(task, cx),
        }
    }

    pub(super) fn close_focused(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let env = self.active.clone();
        let focused = self.envs.get(&env).and_then(|live| live.focused);
        if let Some(id) = focused {
            self.close_tab_asking(id, window, cx);
        }
    }

    pub(super) fn palette_overlay(
        &self,
        vp_w: f32,
        pal: &Palette,
        cx: &gpui_kit::App,
    ) -> AnyElement {
        let (Some(state), Some(weak)) = (self.palette.clone(), self.self_ref.clone()) else {
            return div().into_any_element();
        };
        if !self.palette_open {
            return div().into_any_element();
        }
        let query = state.read(cx).query(cx).to_string();
        let root = self.palette_root();
        let rows = PaletteRows {
            files: self.palette_files.clone(),
            agents: self.offered_agents(cx),
            envs: self.runtime.order.clone(),
            notes: self.palette_notes(&query),
            note_lines: self.palette_note_lines().to_vec(),
            extensions: self.extension_palette_entries(),
            chat_hits: self.palette_chat_hits().to_vec(),
            tasks: self.palette_tasks.clone(),
            commands: self.palette_commands(),
        };
        let weak_cancel = weak.clone();
        let weak_query = weak.clone();
        let weak_backdrop = weak.clone();
        let left = ((vp_w - PALETTE_W) / 2.0).max(0.0);
        let command =
            Command::new(&state)
                .group(file_group(&rows.files, root.as_deref(), &query))
                .group(
                    CommandGroup::new()
                        .label(PALETTE_GROUP_NEW)
                        .items(rows.agents.iter().map(|preset| {
                            let (glyph, color) = harness_icon(*preset, pal);
                            command_row(
                                self.runtime.settings.acp.harness_name(*preset),
                                (glyph, Some(color)),
                                None,
                            )
                        })),
                )
                .group(CommandGroup::new().label(PALETTE_GROUP_ENV).items(
                    rows.envs.iter().map(|name| {
                        command_row(self.env_label(name), (IconName::Home, None), None)
                    }),
                ))
                .group(
                    CommandGroup::new().label(PALETTE_GROUP_GROUPS).items(
                        in_category(&rows.commands, CommandCategory::GroupsAndGit).map(app_row),
                    ),
                )
                .group(
                    CommandGroup::new()
                        .label(PALETTE_GROUP_VIEW)
                        .items(in_category(&rows.commands, CommandCategory::View).map(app_row)),
                )
                .group(note_group(&rows.notes, &query))
                .group(note_lines_group(&rows.note_lines, &query))
                .group(chat_hits_group(&rows.chat_hits, &query))
                .group(extension_group(&rows.extensions))
                .group(task_group(&rows.tasks))
                .placeholder(PALETTE_PLACEHOLDER)
                .footer(|_, _, cx| palette_footer(cx))
                .on_query(move |query: &str, _: &mut Window, cx: &mut App| {
                    weak_query
                        .update(cx, |shell, cx| {
                            shell.find_palette_files(query, cx);
                            shell.search_notes(query, cx);
                            shell.search_chat_history(query, cx);
                        })
                        .unwrap_or_default();
                })
                .on_confirm(move |path: IndexPath, window: &mut Window, cx: &mut App| {
                    if let Some(cmd) = PaletteCmd::from_path(&path, &rows) {
                        let handle = weak.update(cx, |shell, cx| {
                            shell.apply_palette(cmd, window, cx);
                            cx.notify();
                            shell.focus.clone()
                        });
                        if let Ok(handle) = handle {
                            window.focus(&handle, cx);
                        }
                    }
                })
                .on_cancel(move |window: &mut Window, cx: &mut App| {
                    dismiss(&weak_cancel, window, cx);
                });
        palette_frame(command, left, pal, weak_backdrop, cx)
    }
}

fn extension_group(entries: &[PaletteEntry]) -> CommandGroup {
    CommandGroup::new().label(PALETTE_GROUP_EXTENSIONS).items(
        entries
            .iter()
            .map(|entry| command_row(entry.label.clone(), (entry.icon, None), entry.shortcut())),
    )
}

fn note_group(notes: &[String], query: &str) -> CommandGroup {
    CommandGroup::new()
        .label(PALETTE_GROUP_NOTES)
        .items(notes.iter().map(|note| {
            command_row(
                note.strip_suffix(NOTE_SUFFIX).unwrap_or(note).to_owned(),
                NOTE_GLYPH,
                None,
            )
            .keywords([query.to_owned()])
        }))
}

fn note_lines_group(lines: &[NoteLine], query: &str) -> CommandGroup {
    CommandGroup::new()
        .label(PALETTE_GROUP_NOTE_LINES)
        .items(lines.iter().map(|line| {
            command_row(note_line_label(line), NOTE_LINE_GLYPH, None).keywords([query.to_owned()])
        }))
}

fn palette_frame(
    command: Command,
    left: f32,
    pal: &Palette,
    backdrop: WeakEntity<EnvironmentShell>,
    cx: &App,
) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .child(backdrop_fade(
            PALETTE_BACKDROP_ID,
            dialog_backdrop(pal, cx).occlude().on_mouse_down(
                MouseButton::Left,
                move |_, window, cx| {
                    dismiss(&backdrop, window, cx);
                },
            ),
        ))
        .child(
            div()
                .absolute()
                .left(px(left))
                .top(px(PALETTE_TOP))
                .w(px(PALETTE_W))
                .child(dialog_enter(
                    PALETTE_MOTION_ID,
                    floating_frame(pal)
                        .occlude()
                        .child(command.bordered(false).rounded(px(FLOATING_RADIUS))),
                )),
        )
        .into_any_element()
}

fn dismiss(shell: &WeakEntity<EnvironmentShell>, window: &mut Window, cx: &mut App) {
    shell
        .update(cx, |shell, cx| shell.dismiss_palette(window, cx))
        .unwrap_or_default();
}
