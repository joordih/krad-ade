mod archive;
mod empty;
pub(super) mod fold;
mod overview;
mod switcher;
mod templates;
#[cfg(test)]
mod tests;
pub(super) mod views;

use super::{Load, Menu, Model};
use crate::runtime::extensions::Dock;
use crate::{
    features::kraddies as live_kraddies,
    features::notes as live_notes,
    features::review as live_review,
    features::session as live_session,
    features::settings as live_settings,
    features::variants as live_variants,
    runtime::profile::{Environment, Group},
    ui::{self, INK, MUTED, SECONDARY, SELECTED, SURFACE},
    Page, State,
};
pub(super) use fold::Fold;
pub(super) use overview::SessionSearch;
use rune::{col, el, row, text, Cx, El, ScrollSpec, TextStyle, Tx};
pub(super) fn caption(value: &str, color: u32) -> El {
    text(value.to_owned())
        .font(TextStyle::new(13., 400.).lh(20.))
        .color(crate::ui::theme::color(color))
}
pub(super) fn item(active: bool) -> El {
    row()
        .h(32.)
        .items_center()
        .gap(8.)
        .px(10.)
        .radius(6.)
        .focusable(true)
        .fill(crate::ui::theme::color(if active {
            SELECTED
        } else {
            SURFACE
        }))
        .hover_fill(crate::ui::theme::color(SELECTED))
}
fn rail(m: &Model, env: &Environment, overlay: bool) -> El {
    let mut list = col()
        .key(if overlay {
            "project-drawer"
        } else {
            "project-rail"
        })
        .w(232.)
        .padding(8.)
        .gap(2.)
        .scroll(ScrollSpec::default())
        .child(ui::label("Projects", MUTED).padding(10.));
    let nest = m.bridge.worker_nest(&env.id);
    let is_project = |group: &Group| {
        let for_workers = nest.zip(group.id);
        !for_workers.is_some_and(|(nest, id)| nest.groups.contains(&id))
    };
    let projects = env.groups.iter().enumerate();
    for (index, group) in projects.filter(|(_, group)| is_project(group)) {
        list = list.child(
            item(index == m.group)
                .key(format!("project-{index}"))
                .child(
                    caption(&group.name, INK)
                        .grow(1.)
                        .min_w(0.)
                        .shrink()
                        .truncate(),
                )
                .child(caption(&group.sessions.len().to_string(), MUTED))
                .on_press(move |s: &mut State| {
                    if !matches!(
                        s.home.page,
                        Page::Session | Page::Notes | Page::Editor | Page::Review
                    ) {
                        s.home.navigate(Page::Session);
                    }
                    s.home.select_group(index);
                }),
        );
    }
    list
}
pub(super) const FRAME_INSET: f32 = 8.;

fn heading(title: &str) -> El {
    text(title.to_owned())
        .font(TextStyle::new(18., 600.).lh(26.))
        .color(crate::ui::theme::color(INK))
        .px(10.)
        .py(8.)
}
fn panel(content: El) -> El {
    ui::island::surface(col())
        .grow(1.)
        .min_w(0.)
        .padding(16.)
        .scroll(ScrollSpec::default())
        .child(content)
}
fn body(m: &Model, width: f32, height: f32, fold: Fold, reduced: bool) -> El {
    let docked = fold.open();
    if m.page == Page::Settings {
        return match &m.settings {
            Load::Ready(model) => live_settings::view(model),
            Load::Failed(message) => panel(caption(message, SECONDARY)),
            _ => panel(ui::label("Loading settings…", MUTED)),
        };
    }
    let p = match &m.profile {
        Load::Ready(p) => p,
        Load::Failed(message) => return panel(caption(message, SECONDARY)),
        _ => return panel(ui::label("Loading workspaces…", MUTED)),
    };
    if matches!(m.page, Page::Kraddie | Page::Automations) {
        return live_kraddies::view(&m.kraddies, p, m.page, width);
    }
    let Some(env) = m.environment() else {
        return empty::view(m, width, height);
    };
    if m.page == Page::Variants {
        return live_variants::view(&m.variants, &m.bridge, env, width);
    }
    let Some(group) = m.group() else {
        return empty::view(m, width, height);
    };
    if m.page == Page::Extension {
        return super::extensions::page::view(m, env, width, fold);
    }
    if matches!(m.page, Page::Session | Page::NewChat) {
        return sessions_page(m, env, group, width, height, fold, reduced);
    }
    let mut layout = row().key("project-content").grow(1.).min_w(0.).gap(8.);
    if docked {
        layout = layout.child(rail(m, env, false).key("docked-projects"));
    }
    let body = match m.page {
        Page::Notes => match &m.notes {
            Load::Ready(model) => {
                live_notes::view(model, &m.drafts, reduced, super::templates::docs::tools(m))
            }
            Load::Failed(message) => panel(caption(message, SECONDARY)),
            _ if !env.local && m.ssh_ready(env) && krad_domain::is_rooted(&group.root) => {
                panel(ui::label("Loading notes…", MUTED))
            }
            _ if !env.local => panel(ui::label(
                "Remote notes require a runtime connection",
                MUTED,
            )),
            _ if !krad_domain::is_rooted(&group.root) => {
                panel(ui::label("Select a project to view notes", MUTED))
            }
            _ => panel(ui::label("Loading notes…", MUTED)),
        },
        Page::Editor if !env.local && m.editor_project().is_none() => {
            panel(caption(m.remote_editor_status(), MUTED))
        }
        Page::Editor if !krad_domain::is_rooted(&group.root) => {
            panel(ui::label("Select a project to browse files", MUTED))
        }
        Page::Editor => super::editor::view(m, reduced, width - fold.width(m, width), height),
        _ => live_review::view(&m.review, group, width),
    };
    let body = body.key(format!("home-{:?}", m.page));
    if let Some(banner) = m.ssh_banner(env) {
        layout.child(col().grow(1.).min_w(0.).gap(6.).child(banner).child(body))
    } else {
        layout.child(body)
    }
}
fn empty_project(m: &Model, group: &Group) -> El {
    let mut content = col()
        .key("sessions-empty")
        .grow(1.)
        .center()
        .gap(12.)
        .child(caption(
            &format!("No saved sessions in {}", group.name),
            SECONDARY,
        ));
    if m.can_create_chat() {
        content = content.child(
            item(false)
                .key("New chat")
                .label("New chat")
                .role("button")
                .child(ui::label("New chat  ⌘N", INK))
                .on_press(|s: &mut State, tx: &mut Tx| s.home.new_chat(tx)),
        );
    }
    ui::island::surface(col()).grow(1.).min_w(0.).child(content)
}
fn sessions_page(
    m: &Model,
    env: &Environment,
    group: &Group,
    width: f32,
    height: f32,
    fold: Fold,
    reduced: bool,
) -> El {
    let docked = fold.open();
    let mut layout = row().key("sessions-content").grow(1.).min_w(0.);
    if let Some(rail) = fold::rail(m, env, fold, width) {
        layout = layout.child(rail);
    }
    let content = if m.page == Page::NewChat {
        let reason = if m.can_create_chat() {
            m.creation.problem()
        } else if m.bridge.read_only() {
            Some("Read only · You can draft a message. Reconnect with ⌘R to send.")
        } else if m.bridge.ssh_state(env).is_some() {
            Some(if m.bridge.workspace_host(&env.id).distro().is_some() {
                "Connect to WSL to send a message."
            } else {
                "Connect via SSH to send a message."
            })
        } else if !env.local || !krad_domain::is_rooted(&group.root) {
            Some("Choose a local project to send a message.")
        } else {
            Some("Connecting to Krad…")
        };
        crate::features::chat::start::home_view(
            &m.start_chat,
            &group.name,
            m.bridge.workspace_models(&env.id, m.start_chat.harness),
            m.creation.pending(),
            reason,
            &crate::features::chat::start::Stage {
                games: m.display.arcade_enabled().then_some(&m.arcade),
                available: width - fold.width(m, width),
                height,
                beta: m.display.beta(),
            },
            m.can_create_chat(),
        )
        .key("home-composer")
    } else if let Some(session) = m.selected().and_then(|i| group.sessions.get(i)) {
        let key = m.selected_chat_key();
        let shown_view = || super::extensions::page::docked(m, Dock::SidePanel);
        let aside = live_session::Aside {
            items: m.extensions.dock_items(Dock::SidePanel),
            shown: super::extensions::page::docked_title(m, Dock::SidePanel)
                .map(|title| (title, &shown_view as &dyn Fn() -> El)),
        };
        live_session::view(
            &m.detail,
            &m.chat,
            group,
            session,
            || m.session_conversation(key.as_ref(), width - fold.width(m, width), reduced),
            &live_session::Frame {
                neighbors: (env.local && session.placement.is_none())
                    .then_some((m, &env.id, height)),
                split: m.can_split().then_some(Model::split_terminal),
                file: Some(&|path| m.session_file.view(&group.root, path, m)),
                extension: Some(&|id| super::extensions::page::tab(m, id)),
                aside: Some(&aside),
                mark: Some(&|| m.mark_control()),
                rename: m.can_rename().then_some(Model::begin_rename),
                metrics: m.bridge.chat_metrics(key.as_ref()),
                samples: m.chat.context.samples(),
                can_create: m.can_create_chat(),
                agents: Some(&|width| m.subagents_panel(width, reduced)),
                files: Some(&|width| crate::features::editor::browse::view(m, width)),
                tools: m
                    .settings_ref()
                    .zip(m.bridge.context_chat())
                    .filter(|_| key.is_some())
                    .map(|(preferences, chat)| live_session::header::tools::Offer {
                        preferences,
                        harness: chat.state.harness,
                        root: &group.root,
                    }),
                terminal_offer: Some(&|| {
                    m.terminal_offer(session)
                        .map(live_session::terminal::Offer::view)
                }),
                can_draft: key.is_some(),
                width: width - fold.width(m, width),
                docked,
            },
        )
        .key("home-session-detail")
    } else {
        empty_project(m, group)
    };
    if let Some(banner) = m.ssh_banner(env) {
        layout.child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(6.)
                .child(banner)
                .child(content),
        )
    } else {
        layout.child(content)
    }
}
pub(super) fn menu_surface() -> El {
    col()
        .radius(10.)
        .fill(crate::ui::theme::color(SURFACE))
        .border(1., crate::ui::theme::wash().alpha(0.12))
        .box_shadow(rune::Shadow {
            y: 8.,
            blur: 24.,
            color: rune::Color::BLACK.alpha(0.35),
            ..rune::Shadow::default()
        })
}

fn menu_width(menu: Menu, available: f32) -> f32 {
    let preferred: f32 = if matches!(menu, Menu::RemoveProject | Menu::Folder) {
        440.
    } else {
        300.
    };
    preferred.min(available)
}

fn menu_container(menu: Menu, width: f32, height: f32) -> El {
    menu_surface()
        .key(match menu {
            Menu::Attention => "saved-attention",
            Menu::Views => "view-choices",
            Menu::Folder => "folder-choices",
            _ => "workspace-choices",
        })
        .w(menu_width(menu, width))
        .padding(8.)
        .gap(2.)
        .max_h(height)
        .scroll(ScrollSpec::default())
}

fn popup(m: &Model, cx: &rune::Cx<State>, height: f32) -> El {
    let width = cx.window_size().0;
    let overlay = |body| switcher::overlay_menu(body, width, height);
    match m.menu {
        Menu::Rail { x, y } | Menu::GroupRail { x, y } => {
            return overlay(super::sidebar::menu(m, x, y, width, height))
        }
        Menu::ExtensionFile { x, y } => {
            return overlay(super::extensions::menus::view(m, (x, y), width, height))
        }
        Menu::Tab { x, .. } => return overlay(super::tab_menu::view(m, x, width, height)),
        Menu::Transfer => return overlay(super::cloud::transfer::view(m, width, height)),
        Menu::Cloud => return overlay(super::cloud::view(m, width, height)),
        Menu::Activation => return overlay(super::activation::view(m, width, height)),
        Menu::Toolchain => return overlay(super::toolchain::view(m, width, height)),
        Menu::EditorAgents => return overlay(super::editor_chat::agents(m, width, height)),
        Menu::EditorTerminals => return overlay(super::editor_terminals::popup(m, height)),
        Menu::EditorChat => return overlay(super::editor_chat::popup(m, width, height)),
        Menu::Templates => return templates::popup(m, width, height),
        Menu::Archive => return archive::popup(m, width, height),
        Menu::SessionSearch => return overview::search(m, width, height),
        Menu::Sessions => {
            let left = super::header::switcher_left(cx.chrome_insets(), width);
            return switcher::popup(m, width, height, left);
        }
        Menu::Views => {
            let left = super::header::views_left(m, cx.chrome_insets(), width);
            return views::popup(m, width, height, left);
        }
        _ => {}
    }
    workspace_popup(m, width, height)
}

fn workspace_popup(m: &Model, width: f32, height: f32) -> El {
    let mut menu = menu_container(m.menu, width, height);
    if m.menu == Menu::Chats {
        menu = m.tab_choices(menu, height);
    } else if m.menu == Menu::RemoveProject {
        menu = menu.child(super::remove_project::form(m));
    } else if m.menu == Menu::CloseWorkspace {
        menu = menu.child(super::close_workspace::form(m));
    } else if m.menu == Menu::CloseShell {
        menu = menu.child(super::close_terminal::form(m));
    } else if m.menu == Menu::Rename {
        menu = menu.child(super::rename::form(m));
    } else if m.menu == Menu::Folder {
        menu = menu.child(super::workspace::form(m));
    } else if m.menu == Menu::Projects {
        if let Some(env) = m
            .environment()
            .filter(|_| matches!(m.page, Page::Session | Page::NewChat))
        {
            menu = super::sidebar::view(m, env)
                .w(super::sidebar::WIDTH)
                .key("project-drawer")
                .padding(8.)
                .h(height)
                .fill(crate::ui::theme::color(SURFACE))
                .radius(10.);
        } else if let Some(env) = m.environment() {
            menu = rail(m, env, true)
                .h(height)
                .fill(crate::ui::theme::color(SURFACE))
                .radius(10.);
        } else {
            menu = menu.child(ui::label("No saved projects", MUTED));
        }
    } else if m.menu == Menu::Attention {
        menu = menu.child(heading("Attention"));
        if m.waiting().next().is_none() {
            menu = menu.child(ui::label("No saved requests", MUTED).padding(10.));
        } else {
            menu = menu.child(ui::label("Waiting for input at last save", MUTED).padding(10.));
            for (group, index, title) in m.waiting() {
                menu = menu.child(
                    item(false)
                        .key(format!("waiting-{group}-{index}"))
                        .child(caption(title, INK))
                        .on_press(move |s: &mut State| {
                            s.home.navigate(Page::Session);
                            s.home.select_group(group);
                            s.home.open_session(index);
                        }),
                );
            }
        }
    } else if let Load::Ready(profile) = &m.profile {
        menu = super::workspace::picker(m, menu, profile);
    }
    popup_layer(menu, m.menu, width, height)
}

fn popup_layer(menu: El, kind: Menu, width: f32, height: f32) -> El {
    el().key("home-popup")
        .absolute(0., 44.)
        .size(width, height)
        .child(
            el().w_full()
                .h_full()
                .fill(crate::ui::theme::overlay(0x0000_0066))
                .on_press(|s: &mut State, tx: &mut Tx| {
                    if s.home.menu == Menu::CloseWorkspace {
                        s.home.dismiss_workspace_close(tx);
                    } else if s.home.menu == Menu::RemoveProject {
                        s.home.dismiss_removal(tx);
                    } else {
                        s.home.menu = Menu::Closed;
                    }
                }),
        )
        .child(menu.absolute(menu_left(kind, width), 0.))
}

fn menu_left(menu: Menu, width: f32) -> f32 {
    match menu {
        Menu::Rename
        | Menu::CloseShell
        | Menu::CloseWorkspace
        | Menu::RemoveProject
        | Menu::Folder => (width - menu_width(menu, width)) / 2.,
        Menu::Projects | Menu::Views => 8.,
        Menu::Chats => 180_f32.min((width - 310.).max(0.)),
        _ => (width - 316.).max(0.),
    }
}
fn workspace_warning(m: &Model) -> Option<&str> {
    m.bridge
        .save_error()
        .or(m.sizes.error.as_deref())
        .or(m.pane_edits.error.as_deref())
        .or_else(|| m.archive_error())
        .or_else(|| m.closings.problem())
        .or_else(|| m.split_error())
        .or_else(|| m.side_panel.problem())
        .or_else(|| m.folds.problem())
        .or_else(|| {
            (m.bridge.connected() && matches!(&m.profile, Load::Ready(p) if p.legacy))
                .then_some("Legacy profile · Workspace and session changes are temporary")
        })
}

pub(crate) fn view(s: &State, cx: &Cx<State>) -> El {
    let m = &s.home;
    let warning = workspace_warning(m);
    let update = super::updates::banner(&m.update_check);
    let height = (ui::content_height(cx)
        - if update.is_some() {
            super::updates::HEIGHT
        } else {
            0.
        }
        - if warning.is_some() { 28. } else { 0. })
    .max(0.);
    let window = cx.window_size().0;
    let available = m.workspace_width(window);
    let fold = Fold::new(m.docked(window), m.collapsed);
    let rail = fold.width(m, available);
    let minimum = match m.page {
        Page::Editor => rail + 620.,
        Page::Notes => match &m.notes {
            Load::Ready(notes) => rail + notes.minimum_width(),
            _ => rail,
        },
        Page::Review => 560.,
        Page::Settings => 760.,
        Page::Session if m.selected().is_some() => rail + 400.,
        Page::Session => rail + if m.can_create() { 452. } else { 400. },
        Page::NewChat | Page::Extension => rail + 384.,
        _ => 0.,
    };
    let content = if available < minimum {
        row()
            .key("home-main")
            .grow(1.)
            .min_w(0.)
            .h(height)
            .scroll_x()
            .child(row().w(minimum).h_full().child(body(
                m,
                minimum,
                height,
                fold,
                cx.is_reduced_motion(),
            )))
    } else {
        row()
            .key("home-main")
            .grow(1.)
            .min_w(0.)
            .h(height)
            .child(body(m, available, height, fold, cx.is_reduced_motion()))
    };
    let mut frame = row().w_full().h(height).px(FRAME_INSET).child(content);
    if let Some((attention_width, max_inbox)) = m.inbox_width(window) {
        frame = frame
            .child(ui::split::divider(
                "Resize attention",
                ui::split::Axis::Right,
                attention_width,
                320.,
                max_inbox,
                |s| &mut s.home.inbox_size,
            ))
            .child(m.attention_panel(attention_width));
    }
    let mut root = crate::ui::theme::background(cx).child(super::header::view(
        m,
        cx.chrome_insets(),
        cx.window_size().0,
    ));
    root = root.children(update);
    if let Some(message) = warning {
        root = root.child(
            caption(message, ui::WAITING)
                .key("workspace-warning")
                .role("alert")
                .h(28.)
                .px(12.)
                .truncate()
                .label(message.to_owned()),
        );
    }
    root = root.child(
        frame
            .key("workspace-frame")
            .on_layout_tx(|s: &mut State, bounds, tx| {
                s.home.window_width = bounds[2];
                tx.live_only();
            }),
    );
    overlays(root, m, cx, height, m.inbox_width(window).is_some())
}

fn overlays(mut root: El, m: &Model, cx: &Cx<State>, height: f32, attention_docked: bool) -> El {
    if m.page == Page::Session {
        if let Some(dialog) = m.detail.raw_context(cx.window_size()) {
            return root.child(dialog);
        }
    }
    if matches!(m.page, Page::Session | Page::Editor)
        && m.menu == Menu::Closed
        && m.chat_key().is_some()
        && !m.bridge.read_only()
    {
        root = root.children(crate::features::chat::selection_menu(
            &m.chat,
            cx,
            m.can_create_chat(),
        ));
    }
    if m.menu == Menu::Closed && m.subagent_shown() && !m.bridge.read_only() {
        root = root.children(crate::features::chat::selection_menu(
            m.subagent_chat(),
            cx,
            false,
        ));
    }
    if m.menu == Menu::Usage {
        return root.child(super::usage::view(m, cx.window_size()));
    }
    if !attention_docked && m.menu != Menu::Closed {
        root = root.child(popup(m, cx, height));
    }
    root
}
