use super::{
    content::caption,
    sidebar::marked,
    workspace::menu::{LOCAL, REMOTE},
    Menu, Model,
};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    runtime::profile::Environment,
    ui::tokens::icon,
    ui::{self, INK, MUTED, SECONDARY, SELECTED},
    Page, State,
};
use rune::{el, row, ChromeInsets, Current, El, Tx};

const GUTTERS: f32 = 2. * ui::GUTTER;
const GAP: f32 = 4.;
const FALLBACK_CONTROLS: f32 = 3. * 40. + 2. * 2. + 2. * GAP;
const HOST_LABEL: f32 = 750.;
const FIXED_GAPS: f32 = GAP + BAR_CHILDREN_GAPS;
const FIXED_CONTROLS: f32 = 5.;
const COMPACT_ICONS: f32 = FIXED_GAPS + (FIXED_CONTROLS + 1.) * CONTROL + chats::MIN_STRIP;
const WORKSPACE_LABEL: f32 = SWITCH_LABEL_MIN + WORKSPACE_ROOM + GAP;
const CONTROL: f32 = 32.;
const COMPACT_CONTROL: f32 = 26.;
const WORKSPACE_ROOM: f32 = 124.;
const HOST_ROOM: f32 = 180.;
const BAR_CHILDREN_GAPS: f32 = 7. * GAP;
const CHANGE_VIEW: &str = "Change view";
const VIEWS: Mark = Mark::new(Glyph::Views, "M2 2.5h12v4H2zM2 9.5h5v4H2zM9 9.5h5v4H9z");
const SWITCH_FILL: u32 = 0x12_1212;
const SWITCH_ACTIVE: u32 = 0x2e_2e2e;
const SWITCH_PADDING: f32 = 2.;
const SWITCH_RADIUS: f32 = 7.;
const SWITCH_ITEM: f32 = 28.;
const SWITCH_WIDTH: f32 = 116.;
const SWITCH_ICONS: f32 = 60.;
const SWITCH_ICON: f32 = 16.;
const SWITCH_LABEL_MIN: f32 = COMPACT_ICONS + SWITCH_WIDTH + CONTROL + GAP * 2.;
const SWITCH_ICONS_MIN: f32 = 396.;
const SMALL_CONTROL: f32 = 22.;
const CODE: Mark = Mark::new(Glyph::Code, "M5 4 1 8l4 4M11 4l4 4-4 4M9 2 7 14");
const SWITCH_ITEM_RADIUS: f32 = 5.;
const SWITCH_GAP: f32 = 8.;
const BACK_ROOM: f32 = 84.;
const ADE: &str = "ADE";
const EDITOR: &str = "Editor";
const NO_FILES: &str = "editor-no-files";

fn change_view(m: &Model, size: f32) -> El {
    let open = m.menu == Menu::Views;
    let button = el()
        .key(CHANGE_VIEW)
        .label(CHANGE_VIEW)
        .role("button")
        .help(CHANGE_VIEW)
        .focusable(true)
        .expanded(open)
        .size(size, CONTROL)
        .center()
        .radius(6.)
        .child(icon(VIEWS, 16., if open { INK } else { SECONDARY }))
        .on_press(|s: &mut State, tx: &mut Tx| {
            s.home.toggle(Menu::Views);
            if s.home.menu == Menu::Views {
                super::content::views::focus_active(s.home.page, tx);
            }
        });
    if open {
        button.fill(crate::ui::theme::color(SELECTED))
    } else {
        button.hover_fill(crate::ui::theme::overlay(0xffff_ff0f))
    }
}

fn switch_width(available: f32) -> f32 {
    if available >= SWITCH_LABEL_MIN {
        SWITCH_WIDTH
    } else if available >= SWITCH_ICONS_MIN {
        SWITCH_ICONS
    } else {
        SMALL_CONTROL
    }
}

fn mode_switch(editor: bool, available: f32) -> El {
    let width = switch_width(available);
    let item = |name: &'static str, path: Mark, active: bool, page: Page| {
        let color = if active { INK } else { SECONDARY };
        let button = el()
            .key(name)
            .label(name)
            .help(name)
            .role("button")
            .focusable(true)
            .h(SWITCH_ITEM)
            .center()
            .radius(SWITCH_ITEM_RADIUS)
            .child(if available >= SWITCH_LABEL_MIN {
                ui::label(name, color)
            } else {
                icon(path, SWITCH_ICON, color)
            });
        if active {
            marked(button, true, Current::Page).fill(ui::theme::color(SWITCH_ACTIVE))
        } else {
            button
                .hover_fill(ui::theme::overlay(0xffff_ff0f))
                .on_press(move |s: &mut State| s.home.navigate(page))
        }
    };
    let ade = item(ADE, ui::tokens::HOME, !editor, Page::Session);
    let code = item(EDITOR, CODE, editor, Page::Editor);
    if available < SWITCH_ICONS_MIN {
        return (if editor { ade } else { code }).w(width);
    }
    let half = width / 2. - SWITCH_PADDING;
    row()
        .key("Editor mode")
        .padding(SWITCH_PADDING)
        .radius(SWITCH_RADIUS)
        .fill(ui::theme::color(SWITCH_FILL))
        .child(ade.w(half))
        .child(code.w(half))
}

fn no_files(room: f32) -> Option<El> {
    (room >= SWITCH_ITEM).then(|| {
        el().key(NO_FILES)
            .h(SWITCH_ITEM)
            .w(0.)
            .grow(1.)
            .min_w(0.)
            .mx(SWITCH_GAP)
            .radius(SWITCH_RADIUS)
            .fill(ui::theme::color(SWITCH_FILL))
    })
}

fn back_to_note() -> El {
    row()
        .key("Back to note")
        .label("Back to note")
        .role("button")
        .focusable(true)
        .h(SWITCH_ITEM)
        .px(8.)
        .mr(SWITCH_GAP)
        .radius(SWITCH_ITEM_RADIUS)
        .center()
        .hover_fill(crate::ui::theme::color(SELECTED))
        .child(ui::label("‹ Notes", SECONDARY))
        .on_press(|s: &mut State, tx: &mut Tx| s.home.return_to_note(tx))
}

fn workspace(m: &Model, env: &Environment, available: f32, size: f32) -> El {
    let read_only = m.bridge.read_only();
    let open = m.menu == Menu::Workspaces;
    let button = row()
        .key("Workspaces")
        .expanded(open)
        .press_on_return()
        .label("Workspaces")
        .role("button")
        .help(format!("{} · {}", env.name, env.host))
        .focusable(true)
        .items_center()
        .h(28.)
        .radius(6.)
        .hover_fill(crate::ui::theme::color(SELECTED))
        .on_press(|s: &mut State| s.home.toggle(Menu::Workspaces));
    let is_ready = env.local || m.ssh_ready(env);
    let problem = if read_only {
        Some("Read only")
    } else {
        (!is_ready).then_some("Offline")
    };
    let machine = if env.local { LOCAL } else { REMOTE };
    if available < WORKSPACE_LABEL {
        return button
            .w(size)
            .center()
            .child(icon(machine, 16., SECONDARY))
            .children(problem.map(|_| ui::dot(ui::WAITING).absolute(size - 8., 3.)));
    }
    let mut picker = button
        .px(8.)
        .gap(6.)
        .min_w(0.)
        .shrink()
        .child(icon(machine, 15., MUTED))
        .child(caption(&env.name, INK).min_w(0.).shrink().truncate_fade());
    let detail =
        problem.or_else(|| (!env.local && env.host != env.name).then_some(env.host.as_str()));
    if let Some(detail) = detail.filter(|_| available >= HOST_LABEL) {
        let color = if problem.is_some() {
            ui::WAITING
        } else {
            MUTED
        };
        picker = picker.child(caption(detail, color).min_w(0.).shrink().truncate_fade());
    }
    picker.child(icon(
        if open {
            Mark::new(Glyph::ChevronUp, "M3 10l5-5 5 5")
        } else {
            Mark::new(Glyph::ChevronDown, "M3 6l5 5 5-5")
        },
        12.,
        MUTED,
    ))
}

fn session_room(available: f32, size: f32) -> f32 {
    let workspace = if available < WORKSPACE_LABEL {
        size
    } else if available >= HOST_LABEL {
        HOST_ROOM
    } else {
        WORKSPACE_ROOM
    };
    available - FIXED_CONTROLS * size - workspace - FIXED_GAPS
}

fn tab_strip(m: &Model, available: f32, size: f32) -> Option<El> {
    let grid = if show_settings(available) {
        size + GAP
    } else {
        0.
    };
    let back = if m.at_note_source() { BACK_ROOM } else { 0. };
    let room = session_room(available, size)
        - grid
        - back
        - usage_width(m, available, size)
        - switch_width(available)
        - GAP;
    if m.page == Page::Editor {
        return crate::features::editor::tab_strip::view(&m.editor, &m.drafts, room)
            .or_else(|| no_files(room - 2. * SWITCH_GAP));
    }
    chats::view(m, room).map(|strip| strip.key("session-tab-strip"))
}

fn dimensions(chrome: ChromeInsets, width: f32) -> (f32, f32) {
    let reserved = if chrome.leading > 0. || chrome.trailing > 0. {
        chrome.leading + chrome.trailing
    } else {
        FALLBACK_CONTROLS
    };
    let available = (width - reserved - GUTTERS).max(0.);
    let size = if available < SWITCH_ICONS_MIN {
        SMALL_CONTROL
    } else if available < COMPACT_ICONS + SWITCH_ICONS + GAP {
        COMPACT_CONTROL
    } else {
        CONTROL
    };
    (available, size)
}

pub(super) fn switcher_left(chrome: ChromeInsets, width: f32) -> f32 {
    let (_, size) = dimensions(chrome, width);
    chrome.leading + ui::GUTTER + size + GAP
}

fn usage_width(m: &Model, available: f32, size: f32) -> f32 {
    if available >= HOST_LABEL
        && m.bridge.usage_indicator() == Some(krad_domain::UsageIndicator::Shown)
    {
        size + GAP
    } else {
        0.
    }
}

fn show_settings(available: f32) -> bool {
    available >= COMPACT_ICONS + switch_width(available) + CONTROL + 2. * GAP
}

pub(super) fn views_left(m: &Model, chrome: ChromeInsets, width: f32) -> f32 {
    let (_, size) = dimensions(chrome, width);
    let buttons = if m.docked(width) && !m.collapsed {
        2.
    } else {
        3.
    };
    chrome.leading + ui::GUTTER + buttons * (size + GAP) + GAP
}

fn room(m: &Model, chrome: ChromeInsets, width: f32) -> (Room, Option<krad_update::AppVersion>) {
    let (available, size) = dimensions(chrome, width);
    let updates = m
        .available_release()
        .filter(|_| available >= COMPACT_ICONS + super::updates::MAX_WIDTH + GAP);
    let available = if updates.is_some() {
        available - super::updates::width(m) - GAP
    } else {
        available
    };
    (Room { available, size }, updates)
}

pub(super) fn extension_buttons(
    m: &Model,
    chrome: ChromeInsets,
    width: f32,
) -> super::extensions::Buttons {
    if room(m, chrome, width).0.available >= HOST_LABEL {
        m.extension_buttons()
    } else {
        super::extensions::Buttons::default()
    }
}

pub(super) fn view(m: &Model, chrome: ChromeInsets, width: f32) -> El {
    let (Room { available, size }, updates) = room(m, chrome, width);
    let extensions = extension_buttons(m, chrome, width);
    let available = available - f32::from(ui::widgets::index(extensions.count())) * (size + GAP);
    let mut bar = ui::title_row(chrome);
    let sidebar_open = if m.docked(width) {
        !m.collapsed
    } else {
        m.menu == Menu::Projects
    };
    let menu = ui::button(
        "Toggle sidebar",
        crate::ui::glyphs::Glyph::Menu.or(&ui::MENU),
    )
    .expanded(sidebar_open)
    .w(size)
    .on_press(move |s: &mut State| s.home.toggle_projects(width));
    let all = ui::button("All sessions", crate::ui::glyphs::Glyph::Grid.or(&ui::GRID))
        .w(size)
        .expanded(m.menu == Menu::Sessions)
        .on_press(|s: &mut State, tx: &mut Tx| {
            s.home.toggle(Menu::Sessions);
            if s.home.menu == Menu::Sessions
                && s.home
                    .environment()
                    .is_some_and(|env| sessions::count(env) > 0)
            {
                tx.focus("switch-session-0", false);
            }
        });
    let search = ui::button("Search", crate::ui::glyphs::Glyph::Search.or(&ui::SEARCH))
        .w(size)
        .mr(GAP)
        .frame_motion(crate::ui::motion::INSTANT)
        .on_press(|s: &mut State, tx: &mut Tx| super::commands::open_palette(s, tx));
    bar = bar.child(menu);
    if !sidebar_open {
        bar = bar.child(all);
    }
    bar = bar
        .child(search)
        .child(change_view(m, size))
        .child(mode_switch(m.page == Page::Editor, available))
        .children(super::extensions::group(&extensions.left, size, GAP));
    if m.at_note_source() {
        bar = bar.child(back_to_note());
    }
    let tabs = tab_strip(m, available, size);
    let empty = tabs.is_some() && m.page == Page::Editor && !m.editor.has_open_files();
    let spacer = (!empty).then(|| el().grow(1.));
    finish(
        m,
        bar.children(tabs).children(spacer),
        chrome,
        Room { available, size },
        &extensions.right,
        updates,
    )
}

#[derive(Clone, Copy)]
struct Room {
    available: f32,
    size: f32,
}

fn finish(
    m: &Model,
    mut bar: El,
    chrome: ChromeInsets,
    room: Room,
    extensions: &[crate::runtime::extensions::Button],
    updates: Option<krad_update::AppVersion>,
) -> El {
    let Room { available, size } = room;
    if let Some(env) = m.environment() {
        bar = bar.child(workspace(m, env, available, size));
    }
    bar = bar.children(super::extensions::group(extensions, size, GAP));
    if usage_width(m, available, size) > 0. {
        bar = bar.child(
            ui::button("Usage", &super::usage::ICON)
                .w(size)
                .role("button")
                .help("Usage")
                .press_on_return()
                .on_press(|s: &mut State| s.home.toggle_usage()),
        );
    }
    if show_settings(available) {
        bar = bar.child(
            ui::button(
                "Open settings",
                crate::ui::glyphs::Glyph::Settings.or(&ui::SETTINGS),
            )
            .role("button")
            .w(size)
            .help(format!(
                "Settings · {}",
                crate::features::palette::settings_hint(rune::KeyPlatform::current())
            ))
            .on_press(|s: &mut State| s.home.navigate(Page::Settings)),
        );
    }
    let mut bell = ui::button("Attention", crate::ui::glyphs::Glyph::Bell.or(&ui::BELL))
        .w(size)
        .on_press(|s: &mut State| s.home.toggle(Menu::Attention));
    if m.needs_attention() {
        bell = bell.child(ui::dot(ui::WAITING).absolute(size / 2. + 3., 7.));
    }
    ui::finish_bar(
        bar.child(bell)
            .children(updates.map(|version| super::updates::trigger(m, version))),
        chrome,
        GAP,
    )
}

mod chats;
mod history;
mod sessions;

pub(crate) use chats::{OpenTab, TabItem};
pub(super) use sessions::TabWidth;

#[cfg(test)]
#[path = "../../tests/flows/header_accessibility.rs"]
mod accessibility;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        runtime::profile::{Group, Profile, Session},
        test_support::press,
        ui::Load,
    };
    use rune::{Env, Runtime};

    fn scene(width: f32, chrome: ChromeInsets) -> Runtime<State> {
        let mut state = State::default();
        state.home.profile = Load::Ready(Profile {
            environments: vec![Environment {
                name: "Very long workspace name ".repeat(6),
                host: "Very long host name ".repeat(6),
                ..Environment::default()
            }],
            ..Profile::default()
        });
        let mut rt = Runtime::new(
            state,
            |s: &State, cx| {
                rune::col()
                    .w_full()
                    .child(view(&s.home, cx.chrome_insets(), cx.window_size().0))
            },
            (width, 100.),
            Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.set_chrome_insets(chrome);
        rt.set_strict_keys(true);
        rt.frame(0.);
        rt
    }

    #[test]
    fn change_view_and_workspaces_fit_between_window_controls() {
        for (width, left, right) in [
            (360., 0., 0.),
            (420., 0., 0.),
            (444., 0., 0.),
            (508., 0., 0.),
            (568., 0., 0.),
            (784., 0., 0.),
            (898., 0., 0.),
            (440., 78., 0.),
            (600., 0., 130.),
            (760., 78., 0.),
            (900., 0., 0.),
            (1440., 78., 0.),
        ] {
            let mut chrome = ChromeInsets::default();
            chrome.leading = left;
            chrome.trailing = right;
            let mut rt = scene(width, chrome);
            let end = width
                - if left + right == 0. {
                    FALLBACK_CONTROLS
                } else {
                    right
                };
            let mut previous = left;
            let (search, _) = rt.find("Search").unwrap_or_default();
            assert!(search > previous && search < end, "Search at {width}");
            previous = search;
            for (name, menu) in [
                (CHANGE_VIEW, Menu::Views),
                ("Workspaces", Menu::Workspaces),
                ("Attention", Menu::Attention),
            ] {
                let (x, _) = rt.find(name).unwrap_or_default();
                assert!(
                    x > previous && x < end,
                    "{name} at {x} outside {previous}..{end} at {width}"
                );
                rt.update(|s, _| s.home.menu = Menu::Closed);
                rt.frame(0.1);
                press(&mut rt, name);
                assert!(rt.state.home.menu == menu, "{name} at {width}");
                previous = x;
            }
            press(&mut rt, EDITOR);
            assert_eq!(rt.state.home.page, Page::Editor);
            press(&mut rt, ADE);
            assert_eq!(rt.state.home.page, Page::Session);
        }
    }

    #[test]
    fn change_view_replaces_the_section_tabs() {
        let mut rt = scene(1440., ChromeInsets::default());
        for name in ["Sessions", "Notes", "Review", "Kraddies", "Automations"] {
            assert!(rt.find(name).is_none(), "{name} still in the header");
        }
        press(&mut rt, CHANGE_VIEW);
        assert!(rt.state.home.menu == Menu::Views);
    }

    fn editor(session: Option<usize>) -> Runtime<State> {
        let mut rt = scene(1440., ChromeInsets::default());
        rt.update(|s, _| {
            s.home.profile = Load::Ready(Profile {
                environments: vec![Environment {
                    name: "Workspace".into(),
                    groups: vec![Group {
                        name: "krad-ade".into(),
                        sessions: vec![Session {
                            title: "Split runtime from UI".into(),
                            ..Session::default()
                        }],
                        ..Group::default()
                    }],
                    ..Environment::default()
                }],
                ..Profile::default()
            });
            s.home.page = Page::Editor;
            s.home.session = session;
        });
        rt.frame(0.1);
        rt
    }

    #[test]
    fn the_editor_shows_its_open_files_instead_of_the_chats() {
        let mut rt = editor(Some(0));
        let file = std::path::PathBuf::from("src/main.rs");
        rt.update(|s, _| {
            let home = &mut s.home;
            home.editor
                .open_project_file(std::path::Path::new(""), file, &home.drafts);
        });
        rt.frame(0.1);
        let (_, y) = rt.find("editor-tab-0").unwrap_or_default();
        assert!(y > 0. && y < ui::BAR_HEIGHT);
        for name in ["Chat tabs", "New chat tab", NO_FILES] {
            assert!(rt.find(name).is_none(), "{name} beside the files");
        }
        press(&mut rt, "editor-tab-close-0");
        assert!(rt.find("editor-tab-0").is_none());
        assert!(rt.find(NO_FILES).is_some());
    }

    #[test]
    fn the_editor_leaves_the_tab_space_empty_without_files_and_ade_returns_to_sessions() {
        let mut rt = editor(None);
        for name in [
            ADE,
            EDITOR,
            CHANGE_VIEW,
            NO_FILES,
            "Workspaces",
            "Attention",
            "Search",
        ] {
            assert!(rt.find(name).is_some(), "Missing {name}");
        }
        for name in ["Sessions", "Notes", "Review", "Kraddies", "Automations"] {
            assert!(rt.find(name).is_none(), "{name} shown in the editor");
        }
        let (ade, _) = rt.find(ADE).unwrap_or_default();
        let (editor, _) = rt.find(EDITOR).unwrap_or_default();
        let (empty, _) = rt.find(NO_FILES).unwrap_or_default();
        let (workspaces, _) = rt.find("Workspaces").unwrap_or_default();
        assert!(ade < editor && editor < empty && empty < workspaces);
        press(&mut rt, ADE);
        assert_eq!(rt.state.home.page, Page::Session);
        assert!(rt.find(ADE).is_some());
        press(&mut rt, EDITOR);
        assert_eq!(rt.state.home.page, Page::Editor);
    }
}
