use super::{HOVER, MENU_BORDER, MENU_FILL, OVERFLOW_RADIUS, OVERFLOW_SIZE};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    features::settings::{
        mcp::toggle_server,
        skills::{set_all, Library, Plugin},
        Model as Preferences,
    },
    shell::SettingsPage,
    ui::{
        tokens::{icon, ink, label, DIM, FG, SOFT},
        widgets::switch,
    },
    State,
};
use krad_domain::{
    enabled_count, AgentPreset, LibrarySkill, McpServer, McpServerState, SkillHarness,
    PROJECT_MCP_FILE,
};
use rune::{col, el, row, Color, El, ScrollSpec, Shadow, Tx};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

pub(in crate::features::session) const TOOLS: &str = "Chat tools";
const ICON: Mark = Mark::new(Glyph::Plug, "M6 2v3M10 2v3M4 5h8v3a4 4 0 0 1-8 0zM8 12v2.5");
const CHEVRON: Mark = Mark::new(Glyph::ChevronRight, "M6 4l4 4-4 4");
const PLUS: Mark = Mark::new(Glyph::Add, "M8 3v10M3 8h10");
const FILE: Mark = Mark::new(Glyph::File, "M4 2H9L12 5V14H4ZM9 2V5H12");
const GEAR: Mark = Mark::new(
    Glyph::Sliders,
    "M2.5 5h6M11.5 5h2M2.5 11h2M7.5 11h6M10 3.5v3M6 9.5v3",
);
const WIDTH: f32 = 212.;
const SUBMENU_WIDTH: f32 = 300.;
const ROW: f32 = 32.;
const MAX_LIST: f32 = ROW * 9.;
const HOVER_ENTER: Duration = Duration::from_millis(120);
const HOVER_LEAVE: Duration = Duration::ZERO;
const NO_SERVERS: &str = "No MCP servers configured";
const NO_PLUGINS: &str = "No plugins found";
const NO_SKILLS: &str = "No skills found";
const LOADING: &str = "Looking for skills…";
const GATEWAY_ONLY: &str = "Krad starts these for Gateway chats";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tools {
    #[default]
    Closed,
    Open,
    Showing(Topic),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Topic {
    Mcp,
    Plugins,
    Skills,
}

impl Topic {
    const ALL: [Self; 3] = [Self::Mcp, Self::Plugins, Self::Skills];

    const fn title(self) -> &'static str {
        match self {
            Self::Mcp => "MCP",
            Self::Plugins => "Plugins",
            Self::Skills => "Skills",
        }
    }

    const fn key(self) -> &'static str {
        match self {
            Self::Mcp => "tools-mcp",
            Self::Plugins => "tools-plugins",
            Self::Skills => "tools-skills",
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Offer<'a> {
    pub(crate) preferences: &'a Preferences,
    pub(crate) harness: AgentPreset,
    pub(crate) root: &'a Path,
}

const fn library_harness(harness: AgentPreset) -> Option<SkillHarness> {
    match harness {
        AgentPreset::ClaudeCode => Some(SkillHarness::ClaudeCode),
        AgentPreset::Codex => Some(SkillHarness::Codex),
        AgentPreset::Opencode => Some(SkillHarness::Opencode),
        _ => None,
    }
}

fn offered(library: &Library, harness: AgentPreset) -> Vec<&LibrarySkill> {
    let own = library_harness(harness);
    library
        .skills()
        .iter()
        .filter(|skill| {
            own.is_none_or(|own| {
                skill
                    .places
                    .iter()
                    .any(|place| place.harness == own || place.harness == SkillHarness::Shared)
            })
        })
        .collect()
}

fn set(tools: Tools) -> impl Fn(&mut State) {
    move |s| s.home.detail.tools = tools
}

fn reload(s: &mut State) {
    if let Some(preferences) = s.home.settings_mut() {
        preferences.reload_library();
    }
}

pub(in crate::features::session) fn button(tools: Tools) -> El {
    let is_open = tools != Tools::Closed;
    row()
        .key(TOOLS)
        .label(TOOLS)
        .help("MCP servers, plugins and skills")
        .role("button")
        .expanded(is_open)
        .focusable(true)
        .press_on_return()
        .size(OVERFLOW_SIZE, OVERFLOW_SIZE)
        .radius(OVERFLOW_RADIUS)
        .center()
        .hover_fill(crate::ui::theme::wash().alpha(HOVER))
        .child(icon(ICON, 16., if is_open { FG } else { SOFT }))
        .on_press(move |s: &mut State| {
            s.home.detail.tools = if is_open { Tools::Closed } else { Tools::Open };
            reload(s);
        })
}

fn surface(width: f32) -> El {
    col()
        .w(width)
        .padding(5.)
        .radius(8.)
        .fill(ink(MENU_FILL))
        .border(1., crate::ui::theme::wash().alpha(MENU_BORDER))
        .hit()
        .box_shadow(Shadow {
            y: 16.,
            blur: 48.,
            spread: -6.,
            color: Color::BLACK.alpha(0.6),
            ..Shadow::default()
        })
}

fn separator() -> El {
    el().h(1.)
        .my(5.)
        .fill(crate::ui::theme::wash().alpha(MENU_BORDER))
}

fn line(key: impl Into<String>) -> El {
    row()
        .key(key.into())
        .h(ROW)
        .px(8.)
        .gap(8.)
        .radius(6.)
        .center_y()
}

fn note(text: &str) -> El {
    row()
        .min_h(ROW)
        .px(8.)
        .center_y()
        .child(label(text, 13., DIM).min_w(0.).wrap())
}

fn command(
    key: &'static str,
    name: &'static str,
    mark: Mark,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    line(key)
        .role("menuitem")
        .label(name)
        .focusable(true)
        .press_on_return()
        .hover_fill(crate::ui::theme::wash().alpha(HOVER))
        .child(icon(mark, 14., DIM))
        .child(label(name, 13., FG).grow(1.).min_w(0.).truncate())
        .on_press(press)
}

fn option(
    key: String,
    name: &str,
    detail: &str,
    on: bool,
    toggle: impl Fn(&mut Preferences) + 'static,
) -> El {
    let mut text = row().grow(1.).min_w(0.).gap(8.).center_y().child(
        label(name, 13., if on { FG } else { DIM })
            .min_w(0.)
            .shrink()
            .truncate(),
    );
    if !detail.is_empty() {
        text = text.child(label(detail, 12., DIM).min_w(0.).shrink().truncate());
    }
    line(key)
        .role("menuitemcheckbox")
        .label(name)
        .checked(on)
        .focusable(true)
        .press_on_return()
        .hover_fill(crate::ui::theme::wash().alpha(HOVER))
        .child(text)
        .child(switch(on, true))
        .on_press(move |s: &mut State| {
            if let Some(preferences) = s.home.settings_mut() {
                toggle(preferences);
            }
        })
}

fn list(rows: Vec<El>) -> El {
    col()
        .max_h(MAX_LIST)
        .scroll(ScrollSpec::default())
        .children(rows)
}

fn server(index: usize, server: &McpServer) -> El {
    let toggled = server.clone();
    option(
        format!("tools-server-{index}"),
        server.name.as_str(),
        "",
        server.state == McpServerState::Enabled,
        move |preferences| preferences.save_now(|settings| toggle_server(settings, &toggled)),
    )
}

fn open_project_file(root: PathBuf) -> impl Fn(&mut State, &mut Tx) {
    move |s, _| {
        s.home.detail.close_menu();
        s.home.navigate(crate::Page::Editor);
        s.home.editor.open_project_line(
            &root,
            PathBuf::from(PROJECT_MCP_FILE),
            None,
            &s.home.drafts,
        );
    }
}

fn mcp(offer: Offer<'_>) -> El {
    let servers = &offer.preferences.applied().mcp.servers;
    let project = offer.preferences.library().project_servers();
    let from_project = project.map_or(&[][..], |file| &file.servers);
    let mut menu = surface(SUBMENU_WIDTH);
    if servers.is_empty() && from_project.is_empty() {
        menu = menu.child(note(NO_SERVERS));
    } else {
        let rows = servers
            .iter()
            .enumerate()
            .map(|(index, entry)| server(index, entry))
            .chain(from_project.iter().enumerate().map(|(index, entry)| {
                line(format!("tools-project-server-{index}"))
                    .child(
                        label(entry.name.as_str(), 13., FG)
                            .grow(1.)
                            .min_w(0.)
                            .truncate(),
                    )
                    .child(label("Project", 12., DIM))
            }))
            .collect();
        menu = menu.child(list(rows));
    }
    if offer.harness != AgentPreset::Gateway && !servers.is_empty() {
        menu = menu.child(note(GATEWAY_ONLY));
    }
    menu = menu.child(separator()).child(command(
        "tools-add-server",
        "Add a server…",
        PLUS,
        |s, _| {
            s.home
                .show_settings(SettingsPage::McpServers { is_adding: true });
        },
    ));
    menu.child(if project.is_some() {
        command(
            "tools-project-file",
            "Configuration file",
            FILE,
            open_project_file(offer.root.to_path_buf()),
        )
    } else {
        command("tools-servers", "Manage servers", GEAR, |s, _| {
            s.home
                .show_settings(SettingsPage::McpServers { is_adding: false });
        })
    })
}

fn plugin(offer: Offer<'_>, index: usize, plugin: &Plugin) -> El {
    let on = plugin.is_enabled(offer.preferences.applied());
    let keys = plugin.keys.clone();
    option(
        format!("tools-plugin-{index}"),
        &plugin.name,
        &plugin.contents(),
        on,
        move |preferences| preferences.save_now(|settings| set_all(settings, &keys, !on)),
    )
}

fn empty(library: &Library, fallback: &str) -> El {
    note(library.problem().unwrap_or(if library.is_loading() {
        LOADING
    } else {
        fallback
    }))
}

fn manage(menu: El) -> El {
    menu.child(separator()).child(command(
        "tools-manage",
        "Manage in Settings",
        GEAR,
        |s, _| {
            s.home.show_settings(SettingsPage::Skills);
        },
    ))
}

fn plugins(offer: Offer<'_>) -> El {
    let library = offer.preferences.library();
    let rows: Vec<El> = library
        .plugins()
        .iter()
        .enumerate()
        .map(|(index, entry)| plugin(offer, index, entry))
        .collect();
    let menu = surface(SUBMENU_WIDTH);
    manage(if rows.is_empty() {
        menu.child(empty(library, NO_PLUGINS))
    } else {
        menu.child(list(rows))
    })
}

fn skills(offer: Offer<'_>) -> El {
    let library = offer.preferences.library();
    let settings = &offer.preferences.applied().skills;
    let rows: Vec<El> = offered(library, offer.harness)
        .into_iter()
        .map(|skill| {
            let on = settings.is_enabled(&skill.key);
            let key = skill.key.clone();
            option(
                format!("tools-skill-{}-{}", skill.key.kind.label(), skill.key.name),
                &skill.key.name,
                "",
                on,
                move |preferences| {
                    preferences.save_now(|settings| settings.skills.set_enabled(key.clone(), !on));
                },
            )
        })
        .collect();
    let menu = surface(SUBMENU_WIDTH);
    manage(if rows.is_empty() {
        menu.child(empty(library, NO_SKILLS))
    } else {
        menu.child(list(rows))
    })
}

fn count(offer: Offer<'_>, topic: Topic) -> usize {
    let settings = offer.preferences.applied();
    let library = offer.preferences.library();
    match topic {
        Topic::Mcp => {
            settings.mcp.enabled_servers().count()
                + library
                    .project_servers()
                    .map_or(0, |file| file.servers.len())
        }
        Topic::Plugins => library
            .plugins()
            .iter()
            .filter(|plugin| plugin.is_enabled(settings))
            .count(),
        Topic::Skills => {
            let own: Vec<LibrarySkill> = offered(library, offer.harness)
                .into_iter()
                .cloned()
                .collect();
            enabled_count(&own, &settings.skills)
        }
    }
}

pub(in crate::features::session) fn menu(tools: Tools, offer: Offer<'_>) -> El {
    let mut root =
        surface(WIDTH)
            .key("tools-menu")
            .role("menu")
            .label(TOOLS)
            .child(row().h(ROW).px(8.).center_y().child(label(
                offer.harness.display_name(),
                13.,
                DIM,
            )));
    for topic in Topic::ALL {
        let is_shown = tools == Tools::Showing(topic);
        let mut item = line(topic.key())
            .role("menuitem")
            .label(topic.title())
            .expanded(is_shown)
            .focusable(true)
            .press_on_return()
            .hover_fill(crate::ui::theme::wash().alpha(HOVER))
            .child(label(topic.title(), 13., FG).grow(1.));
        let count = count(offer, topic);
        if count > 0 {
            item = item.child(label(count.to_string(), 12., DIM));
        }
        if is_shown {
            item = item.fill(crate::ui::theme::wash().alpha(HOVER));
        }
        root = root.child(
            item.child(icon(CHEVRON, 12., DIM))
                .hover_delays(HOVER_ENTER, HOVER_LEAVE)
                .on_hover(set(Tools::Showing(topic)))
                .on_press(set(Tools::Showing(topic))),
        );
    }
    let submenu = match tools {
        Tools::Showing(Topic::Mcp) => Some(mcp(offer)),
        Tools::Showing(Topic::Plugins) => Some(plugins(offer)),
        Tools::Showing(Topic::Skills) => Some(skills(offer)),
        _ => None,
    };
    row()
        .key("tools-popover")
        .gap(4.)
        .items_start()
        .children(submenu.map(|submenu| submenu.key("tools-submenu").role("menu")))
        .child(root)
        .anchored_fit(TOOLS, rune::Side::Bottom, rune::Align::End, 4.)
        .modal_tx(true, |s: &mut State, tx: &mut Tx| {
            s.home.detail.tools = Tools::Closed;
            tx.focus(TOOLS, false);
        })
}

#[cfg(test)]
mod tests;
