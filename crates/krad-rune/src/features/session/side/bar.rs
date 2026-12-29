use super::{show, CLOSE, CLOSE_ICON, CONTROL, REFRESH_ICON};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    features::artifacts,
    features::extension_view::shape,
    features::session::{context, in_side_panel, title as pane_title, Frame, Model},
    runtime::extensions::DockItem,
    runtime::profile::Session,
    ui::plain_text::plain_title,
    ui::tokens::{button, close_icon, icon, ink, label, mono, DIM, FG, SOFT},
    ui::widgets::WHITE,
    State as App,
};
use krad_store::SideTab;
use rune::{col, el, row, Color, El, Key, KeyEvent, Mods, Shadow, Tx};

const HEIGHT: f32 = 52.;
const PAD: f32 = 10.;
const GAP: f32 = 4.;
const CHIP: f32 = 164.;
const CHIP_HEIGHT: f32 = 32.;
const ICON_LIFT: f32 = -0.5;
const ICON_ROOM: f32 = 96.;
const CLOSE_ROOM: f32 = 72.;
const SHELL_CHIP: f32 = 140.;
const MENU_WIDTH: f32 = 232.;
const MENU_ROW: f32 = 34.;
const MENU_FILL: u32 = 0x1c_1c1c;
pub(super) const ADD: &str = "Add to side panel";
const ADD_ICON: Mark = Mark::new(Glyph::Add, "M8 3v10M3 8h10");
const NEW_SHELL: &str = "New terminal";
const EXTENSION: &str = "side-extension";
const EMPTY: &str = "Choose what to keep here";

const TABS: [SideTab; 6] = [
    SideTab::Changes,
    SideTab::Files,
    SideTab::Terminal,
    SideTab::Agents,
    SideTab::Artifacts,
    SideTab::Context,
];

pub(super) const fn title(tab: SideTab) -> &'static str {
    match tab {
        SideTab::Changes => "Files changed",
        SideTab::Files => "Project files",
        SideTab::Terminal => "Terminal",
        SideTab::Agents => "Subagents",
        SideTab::Artifacts => "Artifacts",
        SideTab::Context => context::TAB,
    }
}

const fn short(tab: SideTab) -> &'static str {
    match tab {
        SideTab::Changes => "Changes",
        SideTab::Files => "Files",
        SideTab::Terminal | SideTab::Agents | SideTab::Artifacts | SideTab::Context => title(tab),
    }
}

const fn mark(tab: SideTab) -> Mark {
    match tab {
        SideTab::Changes => Mark::new(Glyph::Diff, "M8 2.5v7M3 6h10M3 13.5h10"),
        SideTab::Files => Mark::new(Glyph::Folder, "M2 3.5h4l2 2h6v7H2z"),
        SideTab::Terminal => Mark::new(Glyph::Command, "M2 3h12v10H2zM5 6l2 2-2 2M8.5 10H11"),
        SideTab::Agents => Mark::new(
            Glyph::Graph,
            "M8 5v3M3.5 11V8h9v3M6 1.5h4V5H6zM1.5 11h4v3.5h-4zM10.5 11h4v3.5h-4z",
        ),
        SideTab::Artifacts => artifacts::MARK,
        SideTab::Context => Mark::new(Glyph::Context, "M8 2a6 6 0 1 0 6 6M8 2v6h6"),
    }
}

const fn letter(tab: SideTab) -> &'static str {
    match tab {
        SideTab::Changes => "D",
        SideTab::Files => "F",
        SideTab::Terminal => "T",
        SideTab::Agents => "A",
        SideTab::Artifacts => "P",
        SideTab::Context => "C",
    }
}

fn open(tab: SideTab, s: &mut App, room: f32, tx: &mut Tx) {
    s.home.detail.show_tab(tab, room);
    tx.focus(title(tab), false);
}

fn chip(tab: SideTab, count: Option<usize>, width: f32, selected: bool) -> El {
    let color = if selected { FG } else { SOFT };
    let name = title(tab);
    let is_tight = width < CHIP;
    let chip = button(name)
        .role("tab")
        .checked(selected)
        .h(CHIP_HEIGHT)
        .max_w(if width < ICON_ROOM { width } else { CHIP })
        .shrink()
        .min_w(0.)
        .px(if is_tight { 8. } else { 10. })
        .gap(if is_tight { 6. } else { 8. })
        .center_y()
        .children((width >= ICON_ROOM).then(|| icon(mark(tab), 14., color).offset(0., ICON_LIFT)))
        .child(
            label(if is_tight { short(tab) } else { name }, 14., color)
                .min_w(0.)
                .shrink()
                .truncate_fade(),
        )
        .on_press(move |s: &mut App| s.home.detail.side.show(tab));
    let mut chip = crate::ui::island::tab(chip, selected);
    if let Some(value) = count {
        chip = chip
            .description(match value {
                1 => "1 file".into(),
                _ => format!("{value} files"),
            })
            .child(label(value.to_string(), 13., DIM));
    }
    if width < CLOSE_ROOM {
        return chip;
    }
    chip.pr(6.).child(
        el().key(format!("close-side-{name}"))
            .role("button")
            .label(format!("Close {name}"))
            .help("Remove from the side panel")
            .size(20., 20.)
            .center()
            .radius(4.)
            .hover_fill(crate::ui::theme::wash().alpha(0.1))
            .child(close_icon(14., DIM))
            .on_press(move |s: &mut App| s.home.detail.close_side_tab(tab)),
    )
}

fn control(key: &'static str, path: Mark) -> El {
    button(key)
        .press_on_return()
        .size(CONTROL, CONTROL)
        .child(icon(path, 16., DIM))
}

fn extension_chip(
    name: &str,
    mark: Option<krad_extensions::api::Icon>,
    width: f32,
    selected: bool,
) -> El {
    let color = if selected { FG } else { SOFT };
    let chip = button(EXTENSION)
        .label(name.to_owned())
        .role("tab")
        .checked(selected)
        .h(CHIP_HEIGHT)
        .max_w(width.min(CHIP))
        .shrink()
        .min_w(0.)
        .px(8.)
        .gap(6.)
        .center_y()
        .children(mark.map(|mark| rune::icon(shape(mark), 14.).color(ink(color))))
        .child(label(name, 14., color).min_w(0.).shrink().truncate_fade())
        .on_press(|s: &mut App| s.home.detail.show_extension());
    let chip = crate::ui::island::tab(chip, selected);
    if width < CLOSE_ROOM {
        return chip;
    }
    chip.child(
        el().key("close-side-extension")
            .role("button")
            .label(format!("Close {name}"))
            .help("Remove from the side panel")
            .size(20., 20.)
            .center()
            .radius(4.)
            .hover_fill(crate::ui::theme::wash().alpha(0.1))
            .child(close_icon(14., DIM))
            .on_press(|s: &mut App| s.home.close_extension_aside()),
    )
}

pub(super) fn view(
    model: &Model,
    current: Option<SideTab>,
    (width, wide): (f32, bool),
    frame: &Frame<'_>,
) -> El {
    let changes = current == Some(SideTab::Changes);
    let files = current == Some(SideTab::Files);
    let refreshable = files || (changes && model.side.patches.loaded());
    let buttons = 2. + f32::from(u8::from(refreshable));
    let open = &model.side.choice.open;
    let aside = frame.aside.and_then(|aside| aside.shown.as_ref());
    let shown = open.len() + usize::from(aside.is_some());
    let count = f32::from(u8::try_from(shown.max(1)).unwrap_or(u8::MAX));
    let room = width - 2. * PAD - buttons * (CONTROL + GAP) - 2. * GAP;
    let chip_width = (room / count - GAP).clamp(0., CHIP);
    let mut list = row()
        .key("side-tabs")
        .label("Session side panel")
        .role("tablist")
        .focus_group()
        .no_focus_follows()
        .gap(GAP)
        .min_w(0.)
        .shrink()
        .center_y();
    if let Some(tab) = current {
        list = list.focus_group_active(title(tab));
    }
    for &tab in open {
        let files = model.changes.count().filter(|_| tab == SideTab::Changes);
        list = list.child(chip(tab, files, chip_width, current == Some(tab)));
    }
    if let Some((name, _)) = aside {
        let mut items = frame.aside.iter().flat_map(|aside| &aside.items);
        let mark = items
            .find(|item| item.is_shown && chip_width >= ICON_ROOM)
            .map(|item| item.icon);
        let selected = model.side.shows_extension;
        list = list.child(extension_chip(name, mark, chip_width, selected));
    }
    let mut bar = row()
        .h(HEIGHT)
        .px(PAD)
        .gap(GAP)
        .center_y()
        .min_w(0.)
        .w_full()
        .child(list)
        .child(
            control(ADD, ADD_ICON)
                .help(ADD)
                .expanded(model.side.adding)
                .on_press(|s: &mut App, tx: &mut Tx| {
                    s.home.detail.side.adding = true;
                    tx.focus(item_key(SideTab::Changes), false);
                }),
        )
        .child(el().grow(1.));
    if files {
        bar = bar.child(
            control("Refresh project files", REFRESH_ICON)
                .on_press(|s: &mut App| s.home.browser.refresh()),
        );
    } else if refreshable {
        bar = bar.child(
            control("Refresh changes", REFRESH_ICON)
                .on_press(|s: &mut App| s.home.detail.invalidate_changes()),
        );
    }
    bar.child(control(CLOSE, CLOSE_ICON).on_press(show(wide, false)))
}

fn item_key(tab: SideTab) -> String {
    format!("side-add-{}", letter(tab))
}

fn offered(model: &Model, session: &Session) -> Vec<SideTab> {
    let has_chat = model
        .active(session)
        .and_then(|index| session.panes.get(index))
        .is_some_and(|pane| pane.kind == krad_domain::NodeKind::Chat);
    TABS.into_iter()
        .filter(|tab| !matches!(tab, SideTab::Context | SideTab::Artifacts) || has_chat)
        .collect()
}

fn choice(tab: SideTab, is_open: bool, room: f32) -> El {
    row()
        .key(item_key(tab))
        .label(title(tab))
        .role("menuitem")
        .checked(is_open)
        .focusable(true)
        .press_on_return()
        .h(MENU_ROW)
        .px(10.)
        .gap(10.)
        .radius(6.)
        .center_y()
        .hover_fill(crate::ui::theme::wash().alpha(0.06))
        .child(icon(mark(tab), 16., SOFT))
        .child(label(title(tab), 14., FG).grow(1.).min_w(0.).truncate())
        .child(mono(letter(tab), 12., DIM))
        .on_press(move |s: &mut App, tx: &mut Tx| open(tab, s, room, tx))
}

fn extension_choice(item: &DockItem) -> El {
    let title = plain_title(&item.title);
    let (extension, view) = (item.extension.clone(), item.view.clone());
    row()
        .key(format!("side-add-{extension}-{view}"))
        .label(title.clone())
        .role("menuitem")
        .checked(item.is_shown)
        .focusable(true)
        .press_on_return()
        .h(MENU_ROW)
        .px(10.)
        .gap(10.)
        .radius(6.)
        .center_y()
        .hover_fill(crate::ui::theme::wash().alpha(0.06))
        .child(rune::icon(shape(item.icon), 16.).color(ink(SOFT)))
        .child(label(title, 14., FG).grow(1.).min_w(0.).truncate())
        .on_press(move |s: &mut App| s.home.press_extension_item(&extension, &view))
}

fn choices(model: &Model, session: &Session, frame: &Frame<'_>) -> El {
    let tabs = offered(model, session);
    let room = frame.width;
    let mut list = col().w_full().role("menu").label(ADD).focus_group();
    for &tab in &tabs {
        let is_open = model.side.choice.open.contains(&tab);
        list = list.child(choice(tab, is_open, room));
    }
    let items = frame.aside.map_or(&[][..], |aside| &aside.items);
    list = list.children(items.iter().map(extension_choice));
    list.on_key(move |s: &mut App, event: &KeyEvent, tx: &mut Tx| {
        let Key::Text(typed) = &event.key else {
            return false;
        };
        if event.mods != Mods::default() {
            return false;
        }
        let Some(&tab) = tabs
            .iter()
            .find(|tab| letter(**tab).eq_ignore_ascii_case(typed))
        else {
            return false;
        };
        open(tab, s, room, tx);
        true
    })
}

pub(super) fn menu(model: &Model, session: &Session, frame: &Frame<'_>) -> El {
    col()
        .key("side-add-menu")
        .anchored_fit(ADD, rune::Side::Bottom, rune::Align::Start, 6.)
        .w(MENU_WIDTH)
        .padding(5.)
        .radius(10.)
        .fill(ink(MENU_FILL))
        .border(1., crate::ui::theme::wash().alpha(0.1))
        .hit()
        .box_shadow(Shadow {
            y: 16.,
            blur: 48.,
            spread: -6.,
            color: Color::BLACK.alpha(0.60),
            ..Shadow::default()
        })
        .child(choices(model, session, frame))
        .modal_tx(true, |s: &mut App, tx: &mut Tx| {
            s.home.detail.side.adding = false;
            tx.focus(ADD, false);
        })
}

pub(super) fn launcher(model: &Model, session: &Session, frame: &Frame<'_>) -> El {
    col().grow(1.).center().child(
        col()
            .w(MENU_WIDTH)
            .gap(10.)
            .child(label(EMPTY, 13., DIM).px(10.))
            .child(choices(model, session, frame)),
    )
}

pub(super) fn shells(model: &Model, session: &Session, frame: &Frame<'_>) -> Option<El> {
    let shells: Vec<usize> = (0..session.panes.len())
        .filter(|&index| in_side_panel(session, index))
        .collect();
    if shells.is_empty() {
        return None;
    }
    let shown = model.split_index(session).or_else(|| model.shell(session));
    let mut strip = row()
        .key("side-shells")
        .role("tablist")
        .label("Terminals")
        .focus_group()
        .no_focus_follows()
        .h(36.)
        .px(PAD)
        .gap(GAP)
        .center_y()
        .scroll_x();
    for index in shells {
        let pane = &session.panes[index];
        let id = pane.id;
        let name = pane_title(pane);
        let selected = shown == Some(index);
        strip = strip.child(
            row()
                .key(format!("side-shell-{}", id.0))
                .label(name.to_owned())
                .role("tab")
                .checked(selected)
                .focusable(true)
                .press_on_return()
                .h(26.)
                .max_w(SHELL_CHIP)
                .px(8.)
                .gap(6.)
                .radius(6.)
                .center_y()
                .fill(if selected {
                    crate::ui::theme::wash().alpha(0.08)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(crate::ui::theme::wash().alpha(0.06))
                .child(
                    label(name, 12., if selected { WHITE } else { SOFT })
                        .min_w(0.)
                        .truncate(),
                )
                .on_press(move |s: &mut App| s.home.detail.show_shell(id))
                .children(selected.then(|| {
                    el().key(format!("close-shell-{}", id.0))
                        .role("button")
                        .label(format!("Close {name}"))
                        .size(16., 16.)
                        .center()
                        .radius(4.)
                        .hover_fill(crate::ui::theme::wash().alpha(0.1))
                        .child(close_icon(12., DIM))
                        .on_press(move |s: &mut App, tx: &mut Tx| {
                            s.home.ask_close_side_shell(id, tx);
                        })
                })),
        );
    }
    if let Some(split) = frame.split {
        strip = strip.child(
            control(NEW_SHELL, ADD_ICON)
                .size(26., 26.)
                .help(NEW_SHELL)
                .on_press(move |s: &mut App| split(&mut s.home)),
        );
    }
    Some(strip)
}
