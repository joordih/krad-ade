use super::{machines, FolderAction, Model, NEW, NEW_WSL};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    runtime::profile::{Environment, Profile},
    shell::{
        activation, archive, close_workspace,
        content::{caption, item},
        remove_project, rename, templates,
    },
    ui::{
        self,
        theme::wash,
        tokens::{icon, label},
        INK, MUTED, SECONDARY,
    },
    Page, State,
};
use rune::{el, row, spacer, Current, El, Tx};

pub(in crate::shell) const LOCAL: Mark =
    Mark::new(Glyph::Monitor, "M2 2.5h12v8H2zM8 11v2.5M5 13.5h6");
pub(in crate::shell) const REMOTE: Mark =
    Mark::new(Glyph::Server, "M2 2h12v5H2zM2 9h12v5H2zM4 4.5h1M4 11.5h1");
const NAME_TEXT: f32 = 13.;
const PLUS: Mark = Mark::new(Glyph::Add, "M3 8h10M8 3v10");
const CHECK: Mark = Mark::new(Glyph::Check, "M3 8l3 3 7-7");
const FOLDER: Mark = Mark::new(Glyph::FolderAdd, "M1.5 3h5l2 2h6v8h-13zM6 9h4M8 7v4");
const BRANCH: Mark = Mark::new(
    Glyph::Branch,
    "M4 2v9M4 11Q12 11 12 6M2 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0M10 4a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
);
const BOX: Mark = Mark::new(Glyph::Box, "M1.5 2h13v3h-13zM3 5v8h10V5M6 8h4");
const TOOL: Mark = Mark::new(Glyph::Sliders, "M2 5h12M2 11h12M5 3v4M10 9v4");
const EDIT: Mark = Mark::new(Glyph::Edit, "M2 11l9-9 3 3-9 9H2zM9 4l3 3M8 14h6");
const REMOVE: Mark = Mark::new(Glyph::Remove, "M2 8h12");
const CLOSE: Mark = Mark::new(Glyph::Close, "M3 3l10 10M13 3 3 13");
const CHAT: Mark = Mark::new(Glyph::Chat, "M2 2h12v9H7l-4 3v-3H2zM5 5h6M5 8h4");
const TEMPLATE: Mark = Mark::new(Glyph::Template, "M2 2h12v12H2zM2 6h12M6 6v8");
const ISSUE: Mark = Mark::new(
    Glyph::Issue,
    "M2 8a6 6 0 1 0 12 0a6 6 0 1 0-12 0M8 5v3M8 11v-.5",
);

fn header(m: &Model) -> El {
    let title = row()
        .items_center()
        .h(36.)
        .pl(10.)
        .child(ui::label("Workspaces", INK))
        .child(spacer());
    if !m.can_open_folder() {
        return title;
    }
    title.child(command(NEW, PLUS).h(28.).fill(wash().alpha(0.08)).on_press(
        |s: &mut State, tx: &mut Tx| s.home.choose_folder(FolderAction::NewWorkspace, tx),
    ))
}

fn choice(index: usize, env: &Environment, active: bool) -> El {
    let mut entry = item(active)
        .key(format!("workspace-{index}"))
        .role("menuitem")
        .label(format!("{} · {}", env.name, env.host))
        .press_on_return()
        .child(icon(if env.local { LOCAL } else { REMOTE }, 16., SECONDARY))
        .child(
            caption(&env.name, INK)
                .grow(1.)
                .min_w(0.)
                .shrink()
                .truncate(),
        );
    if env.name != env.host {
        entry = entry.child(label(&env.host, 12., MUTED).min_w(0.).shrink().truncate());
    }
    if active {
        entry = entry.current(Current::Page).child(icon(CHECK, 16., INK));
    } else {
        entry = entry.child(el().w(16.));
    }
    entry.on_press(move |s: &mut State, tx: &mut Tx| {
        let composer = s.home.page == Page::NewChat;
        s.home.select_environment(index);
        if composer {
            s.home.new_chat(tx);
        }
    })
}

fn command(name: &str, path: Mark) -> El {
    item(false)
        .key(name.to_owned())
        .role("menuitem")
        .label(name.to_owned())
        .press_on_return()
        .h(28.)
        .child(icon(path, 16., SECONDARY))
        .child(label(name, NAME_TEXT, INK).min_w(0.).shrink().truncate())
}

fn section(menu: El, name: &'static str) -> El {
    menu.child(el().h(1.).my(4.).mx(6.).fill(wash().alpha(0.1)))
        .child(label(name, 12., MUTED).mx(10.))
}

pub(in crate::shell) fn picker(m: &Model, menu: El, profile: &Profile) -> El {
    let mut menu = menu
        .role("menu")
        .label("Workspaces")
        .focus_group()
        .focus_group_wrap(true)
        .no_focus_follows()
        .child(header(m));
    for (index, env) in profile.environments.iter().enumerate() {
        menu = menu.child(choice(index, env, index == profile.active));
    }
    if m.folder_actions()
        .any(|action| action == FolderAction::NewWslWorkspace)
    {
        menu = menu.child(
            command(NEW_WSL, REMOTE).on_press(|s: &mut State, tx: &mut Tx| {
                s.home.choose_folder(FolderAction::NewWslWorkspace, tx);
            }),
        );
    }
    for kind in m.machine_kinds() {
        menu =
            menu.child(command(&machines::title(&kind), REMOTE).on_press(
                move |s: &mut State, tx: &mut Tx| s.home.choose_machine(kind.clone(), tx),
            ));
    }
    let mut projects = m
        .folder_actions()
        .filter(|a| {
            !matches!(
                a,
                FolderAction::NewWorkspace | FolderAction::NewWslWorkspace
            )
        })
        .peekable();
    if projects.peek().is_some() || m.can_activate() || m.has_archive() {
        menu = section(menu, "Project");
    }
    for destination in projects {
        let glyph = if destination == FolderAction::AddProject {
            FOLDER
        } else {
            BRANCH
        };
        menu = menu.child(
            command(destination.title(), glyph)
                .on_press(move |s: &mut State, tx: &mut Tx| s.home.choose_folder(destination, tx)),
        );
    }
    if m.has_archive() {
        menu = menu.child(
            command(archive::OPEN, BOX)
                .on_press(|s: &mut State, tx: &mut Tx| s.home.open_archive(tx)),
        );
    }
    if m.can_activate() {
        menu = menu.child(
            command(activation::TITLE, TOOL)
                .on_press(|s: &mut State, tx: &mut Tx| s.home.open_activation(tx)),
        );
    }
    if m.can_use_templates() {
        menu = section(menu, "Start a session")
            .child(
                command(templates::agent::TITLE, CHAT)
                    .on_press(|s: &mut State, tx: &mut Tx| s.home.open_agent(tx)),
            )
            .child(
                command(templates::TEMPLATES, TEMPLATE)
                    .on_press(|s: &mut State, tx: &mut Tx| s.home.open_templates(false, tx)),
            )
            .child(
                command(templates::ISSUES, ISSUE)
                    .on_press(|s: &mut State, tx: &mut Tx| s.home.open_templates(true, tx)),
            );
    }
    manage(m, menu)
}

fn manage(m: &Model, mut menu: El) -> El {
    if m.can_rename_workspace()
        || m.can_remove_project()
        || m.can_remove_worktree()
        || m.can_close_workspace()
    {
        menu = section(menu, "Manage");
    }
    if m.can_rename_workspace() {
        menu = menu.child(
            command(rename::WORKSPACE, EDIT)
                .on_press(|s: &mut State, tx: &mut Tx| s.home.rename_workspace(tx)),
        );
    }
    if m.can_remove_project() {
        menu = menu.child(
            command(remove_project::REMOVE, REMOVE)
                .on_press(|s: &mut State, tx: &mut Tx| s.home.ask_remove_project(tx)),
        );
    }
    if m.can_remove_worktree() {
        menu = menu.child(
            command(remove_project::WORKTREE, REMOVE)
                .on_press(|s: &mut State, tx: &mut Tx| s.home.ask_remove_worktree(tx)),
        );
    }
    if m.can_close_workspace() {
        menu = menu.child(
            command(close_workspace::CLOSE, CLOSE)
                .on_press(|s: &mut State, tx: &mut Tx| s.home.ask_close_workspace(tx)),
        );
    }
    menu
}
