use super::Model;
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    runtime::profile::{Environment, Group, Session},
    ui::tokens::{button, icon, ink, label, FG, RAISED, SOFT},
    ui::{self, DIM, WAITING},
    State,
};
use krad_domain::AttentionKind;
use krad_protocol::AttentionNotice;
use rail::Rail;
use rune::{col, el, row, Current, El, GrowthSpec, ScrollSpec, TextStyle, Tx};

pub(super) const WIDTH: f32 = 240.;
pub(super) const ROW: f32 = 32.;
const GAP: f32 = 8.;
const ROW_GAP: f32 = 10.;
const LIST_GAP: f32 = 2.;
const INSET: f32 = 4.;
const RADIUS: f32 = 6.;
const HOVER: f32 = 0.06;
pub(super) const FOLDER_PLUS: Mark = Mark::new(
    Glyph::FolderAdd,
    "M2 4a1 1 0 0 1 1-1h3l2 2h5a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1ZM6 9h4M8 7v4",
);
const ICON: f32 = 16.;
const ACTION_TEXT: f32 = 14.;
const ROW_TEXT: f32 = 13.;
const LINE: f32 = 20.;
const REGULAR: f32 = 400.;
const MEDIUM: f32 = 500.;
const BADGE: f32 = 18.;
const BADGE_RADIUS: f32 = 4.;
const BADGE_TEXT: f32 = 11.;
const BADGE_WEIGHT: f32 = 600.;
const BADGE_FILL: u32 = 0x3a_3a3a;
const BADGE_INK: u32 = 0xdb_dbdb;
const FAILED: u32 = 0xf1_7471;
const UNREAD: u32 = 0x3b_5cf6;
const DOT_START_SCALE: f32 = 0.5;
const DOT: f32 = 6.;
const SECTION_GAP: f32 = 12.;
const RAIL_ROWS: &str = "rail-rows";
const WAITING_STATUS: &str = "Waiting for input";
const FAILED_STATUS: &str = "Failed";
const FINISHED_STATUS: &str = "Finished";

pub(super) fn status_text(kind: AttentionKind) -> &'static str {
    match kind {
        AttentionKind::Permission | AttentionKind::Ask => WAITING_STATUS,
        AttentionKind::Error => FAILED_STATUS,
        AttentionKind::Finished => FINISHED_STATUS,
    }
}

fn described(element: El, status: Option<AttentionKind>) -> El {
    match status {
        Some(kind) => element.description_static(status_text(kind)),
        None => element,
    }
}

pub(super) fn marked(element: El, current: bool, kind: Current) -> El {
    if current {
        element.current(kind)
    } else {
        element
    }
}

fn initial(value: &str) -> String {
    value
        .trim()
        .chars()
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().collect())
}

pub(super) fn badge(value: &str) -> El {
    el().size(BADGE, BADGE)
        .radius(BADGE_RADIUS)
        .center()
        .fill(ink(BADGE_FILL))
        .child(
            label(initial(value), BADGE_TEXT, BADGE_INK)
                .font(TextStyle::new(BADGE_TEXT, BADGE_WEIGHT).lh(BADGE)),
        )
}

fn entry(selected: bool) -> El {
    let entry = row()
        .role("button")
        .focusable(true)
        .h(ROW)
        .radius(RADIUS)
        .center_y()
        .gap(ROW_GAP)
        .px(GAP);
    if selected {
        entry.fill(ink(RAISED))
    } else {
        entry
    }
}

fn ink_for(selected: bool) -> u32 {
    if selected {
        FG
    } else {
        SOFT
    }
}

fn action(name: &'static str, path: Mark, selected: bool) -> El {
    let action = button(name)
        .px(GAP)
        .gap(ROW_GAP)
        .child(icon(path, ICON, ink_for(selected)))
        .child(
            label(name, ACTION_TEXT, ink_for(selected))
                .font(TextStyle::new(ACTION_TEXT, REGULAR).lh(LINE)),
        )
        .child(el().grow(1.));
    if selected {
        action.fill(ink(RAISED))
    } else {
        action
    }
}

fn actions(m: &Model) -> El {
    let home = m.page == crate::Page::NewChat && !m.inline_draft();
    let mut list = col()
        .gap(LIST_GAP)
        .mb(SECTION_GAP)
        .child(
            marked(
                action("Home", crate::ui::tokens::HOME, home),
                home,
                Current::Page,
            )
            .on_press(|s: &mut State, tx: &mut Tx| s.home.new_chat(tx)),
        )
        .child(
            action("Search sessions", crate::ui::tokens::SEARCH, false)
                .on_press(|s: &mut State, tx: &mut Tx| s.home.search(tx)),
        );
    if m.can_create_chat() {
        list = list.child(
            action("New session", crate::ui::tokens::NEW_SESSION, false)
                .on_press(|s: &mut State, tx: &mut Tx| s.home.new_chat(tx)),
        );
    }
    list
}

fn project(m: &Model, index: usize, group: &Group) -> El {
    let current = index == m.group;
    let target = group.id;
    marked(entry(false), current, Current::Location)
        .hover_fill(crate::ui::theme::wash().alpha(HOVER))
        .key(format!("project-{index}"))
        .label(group.name.clone())
        .child(
            label(&group.name, ROW_TEXT, ink_for(current))
                .font(TextStyle::new(ROW_TEXT, MEDIUM).lh(LINE))
                .grow(1.)
                .min_w(0.)
                .shrink()
                .truncate_fade(),
        )
        .child(label(group.sessions.len().to_string(), ROW_TEXT, DIM))
        .on_secondary_press(move |s: &mut State, press, tx: &mut Tx| {
            if let Some(id) = target {
                s.home.group_menu(id, press.x, press.y, tx);
            }
        })
        .on_press(move |s: &mut State| s.home.select_group(index))
}

pub(super) fn notice_for<'a>(
    items: &'a [AttentionNotice],
    environment: &str,
    session: &Session,
) -> Option<&'a AttentionNotice> {
    items
        .iter()
        .filter(|notice| {
            notice.target.environment.as_str() == environment
                && session
                    .panes
                    .iter()
                    .any(|pane| pane.id == notice.target.terminal)
        })
        .min_by_key(|notice| match notice.kind {
            AttentionKind::Permission | AttentionKind::Ask => 0,
            AttentionKind::Error => 1,
            AttentionKind::Finished => 2,
        })
}

fn session(
    group: &Group,
    item: &Session,
    selected: bool,
    key: &str,
    status: Option<AttentionKind>,
    worker: bool,
) -> El {
    let dot = el()
        .size(DOT, DOT)
        .radius(DOT / 2.)
        .transition(rune::Transition::scale(DOT_START_SCALE).allow_small_scale())
        .transition_motion(crate::ui::motion::POP, crate::ui::motion::INSTANT);
    described(
        marked(entry(selected), selected, Current::Page)
            .key(key)
            .label(item.title.clone()),
        status,
    )
    .child(if worker {
        label("  └─", ROW_TEXT, SOFT)
            .key(format!("{key}-worker"))
            .label("Worker")
    } else {
        badge(&group.name)
    })
    .child(
        label(&item.title, ROW_TEXT, ink_for(selected))
            .grow(1.)
            .min_w(0.)
            .shrink()
            .truncate_fade(),
    )
    .child(match status {
        Some(AttentionKind::Permission | AttentionKind::Ask) => {
            dot.key(format!("{key}-waiting")).fill(ink(WAITING))
        }
        Some(AttentionKind::Error) => dot.key(format!("{key}-failed")).fill(ink(FAILED)),
        Some(AttentionKind::Finished) => dot.key(format!("{key}-unread")).fill(ink(UNREAD)),
        None => el().size(DOT, DOT),
    })
}

fn session_key(group: usize, index: usize) -> String {
    format!("rail-session-{group}-{index}")
}

fn session_row(m: &Model, env: &Environment, group_index: usize, index: usize) -> El {
    let (Some(group), selected) = (env.groups.get(group_index), m.selected()) else {
        return el();
    };
    let Some(item) = group.sessions.get(index) else {
        return el();
    };
    let current = group_index == m.group;
    let chosen = current && selected == Some(index);
    let live = m.bridge.connected();
    let notice = if live {
        notice_for(&m.bridge.inbox.items, &env.id, item).cloned()
    } else {
        None
    };
    let status = notice
        .as_ref()
        .map(|n| n.kind)
        .or_else(|| (!live && item.waiting).then_some(AttentionKind::Ask));
    let target = group.id.zip(item.id);
    session(
        group,
        item,
        chosen,
        &session_key(group_index, index),
        status,
        item.id
            .is_some_and(|id| m.bridge.worker_session(&env.id, id)),
    )
    .on_secondary_press(move |s: &mut State, press, tx: &mut Tx| {
        if let Some((project, id)) = target {
            s.home.rail_menu(project, id, press.x, press.y, tx);
        }
    })
    .on_press(move |s: &mut State| {
        if let Some(active) = notice
            .as_ref()
            .filter(|n| s.home.bridge.inbox.items.contains(n))
        {
            s.home.open_notice(active);
        } else {
            s.home.open_in_group(group_index, index);
        }
    })
}

pub(super) fn menu(m: &Model, x: f32, y: f32, width: f32, height: f32) -> El {
    use super::content::{caption, item, menu_surface};
    use krad_runtime::CloseMode;
    const PADDING: f32 = 6.;
    let group = matches!(m.menu, super::Menu::GroupRail { .. });
    let (key, title, rows) = if group {
        ("rail-group-menu", "Group actions", 2.)
    } else {
        ("rail-session-menu", "Session actions", 3.)
    };
    let menu_height = ROW * rows + PADDING * 2.;
    let w = WIDTH.min(width);
    let mut popup = menu_surface()
        .key(key)
        .role("menu")
        .label(title)
        .focus_group()
        .no_focus_follows()
        .absolute(
            x.clamp(0., width - w),
            (y - ui::BAR_HEIGHT).clamp(0., (height - menu_height).max(0.)),
        )
        .w(w)
        .max_h(height)
        .scroll(ScrollSpec::default())
        .padding(PADDING);
    if group {
        return super::remove_project::group_actions(m, popup);
    }
    let Some(target) = m.close_target(true) else {
        return popup.child(caption("Session no longer available", DIM));
    };
    popup = popup.child(caption(&target.title, DIM).px(10.).h(ROW).truncate_fade());
    for (name, mode, color) in [
        ("Archive session", CloseMode::Archive, FG),
        ("Delete session…", CloseMode::Delete, FAILED),
    ] {
        popup = popup.child(
            item(false)
                .key(name)
                .role("menuitem")
                .label(name)
                .press_on_return()
                .child(caption(name, color))
                .on_press(move |s: &mut State, tx: &mut Tx| s.home.ask_close_item(None, mode, tx)),
        );
    }
    popup
}

fn empty(group: usize) -> El {
    label("No sessions", ROW_TEXT, DIM)
        .key(format!("project-{group}-empty"))
        .h(ROW)
        .px(GAP)
}

fn rows(env: &Environment) -> El {
    let rail = Rail::new(env);
    let keys = rail.clone();
    let build = rail.clone();
    col()
        .key(RAIL_ROWS)
        .w_full()
        .gap(LIST_GAP)
        .growth(GrowthSpec::default())
        .virtual_rows_version(&rail)
        .virtual_rows(
            rail.count,
            ROW,
            move |_: &State, row| keys.key(row).into(),
            move |s: &State, row| build.build(&s.home, row),
        )
}

pub(super) fn view(m: &Model, env: &Environment) -> El {
    let mut list = col()
        .grow(1.)
        .min_h(0.)
        .gap(LIST_GAP)
        .scroll(ScrollSpec::default());
    list = if env.groups.is_empty() {
        list.child(ui::label("No saved projects", ui::MUTED).px(GAP))
    } else {
        list.child(rows(env))
    };
    let rail = col()
        .grow(1.)
        .min_w(0.)
        .h_full()
        .pl(INSET)
        .pr(0.)
        .pt(INSET)
        .gap(LIST_GAP)
        .child(actions(m))
        .child(list);
    if !m.can_open_folder() {
        return rail;
    }
    rail.child(
        action("New workspace", FOLDER_PLUS, false)
            .key("sidebar-new-workspace")
            .press_on_return()
            .help("Create a workspace from a local folder")
            .on_press(|s: &mut State, tx: &mut Tx| {
                s.home.choose_folder(super::FolderAction::NewWorkspace, tx);
            }),
    )
}

mod rail;
#[cfg(test)]
mod tests;
