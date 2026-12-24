mod agent_sessions;
use super::{caption, item, menu_surface, switcher, Model, INK, MUTED, SECONDARY};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    shell::archive::{Row, View, CANCEL, FIND},
    ui::tokens::icon,
    State,
};
use krad_domain::{AcpAgentId, Archive, ResumeId};
use rune::{col, row, spacer, text_input, El, Key, ScrollSpec, TextStyle, Tx};
use std::{rc::Rc, sync::Arc};

const WIDTH: f32 = 480.;
const HEIGHT: f32 = 440.;
const ROW: f32 = 52.;
const MARGIN: f32 = 12.;
const CHAT: Mark = Mark::new(Glyph::Chat, "M2 2h12v9H7l-4 3v-3H2zM5 5h6M5 8h4");
const SESSION: Mark = Mark::new(Glyph::Views, "M2 3h12v10H2zM2 6h12M6 6v7");
const FIRST: &str = "archive-reopen-0";

fn entry(
    index: usize,
    source: &Archive,
    slot: Row,
    enabled: bool,
    now: std::time::SystemTime,
) -> El {
    let (title, context, target) = slot.detail(source);
    let (glyph, closed, subtitle) = match slot {
        Row::Session(i) => {
            let saved = &source.sessions[i];
            let text = if target.is_none() {
                context.to_owned()
            } else {
                [
                    (saved.chats.len(), "chat"),
                    (saved.workers.len(), "worker"),
                    (saved.files.len(), "file"),
                    (saved.shells.len(), "terminal"),
                ]
                .into_iter()
                .filter(|(count, _)| *count > 0)
                .map(|(count, name)| format!("{count} {name}{}", if count == 1 { "" } else { "s" }))
                .collect::<Vec<_>>()
                .join(" · ")
            };
            (SESSION, saved.closed, text)
        }
        Row::Chat(i) => (CHAT, source.chats[i].closed, context.to_owned()),
    };
    let age = crate::features::attention::ago(now, closed);
    let subtitle = if age == "now" {
        format!("{subtitle} · just now")
    } else {
        format!("{subtitle} · {age} ago")
    };
    let label = format!("{title} · {subtitle}");
    let description = col()
        .min_w(0.)
        .grow(1.)
        .shrink()
        .child(caption(title, INK).truncate_fade())
        .child(caption(&subtitle, MUTED).truncate_fade());
    let base = if enabled && target.is_some() {
        item(false)
    } else {
        row().items_center().gap(8.).px(10.)
    };
    let button = base
        .h(ROW)
        .child(icon(glyph, 16., SECONDARY))
        .child(description);
    let open = if let Some(target) = target.filter(|_| enabled) {
        button
            .role("button")
            .label(format!("Reopen {label}"))
            .press_on_return()
            .child(caption("Reopen", SECONDARY))
            .on_press(move |s: &mut State| s.home.reopen(target))
    } else {
        button.label(label)
    };
    let Some(target) = target.filter(|_| enabled) else {
        return open;
    };
    row()
        .w_full()
        .h(ROW)
        .items_center()
        .gap(4.)
        .child(
            open.grow(1.)
                .min_w(0.)
                .shrink()
                .key(format!("archive-reopen-{index}")),
        )
        .child(
            item(false)
                .key(format!("archive-delete-{index}"))
                .label(format!("Delete archived {title}"))
                .role("button")
                .press_on_return()
                .child(caption("Delete", SECONDARY))
                .on_press(move |s: &mut State, tx: &mut Tx| s.home.ask_delete_archived(target, tx)),
        )
}

fn list(source: Arc<Archive>, rows: Rc<[Row]>, enabled: bool, query: &str) -> El {
    if rows.is_empty() {
        return caption(
            if query.is_empty() {
                "No archived sessions or chats"
            } else {
                "No matches"
            },
            MUTED,
        )
        .padding(MARGIN);
    }
    let now = std::time::SystemTime::now();
    let items = col()
        .w_full()
        .focus_group()
        .no_focus_follows()
        .growth(rune::GrowthSpec::default())
        .virtual_rows_version((query, rows.len()))
        .virtual_rows(
            rows.len(),
            ROW,
            |_: &State, index| format!("archived-{index}").into(),
            move |_: &State, index| entry(index, &source, rows[index], enabled, now),
        );
    col()
        .key(format!("archive-results-{query}"))
        .min_h(0.)
        .shrink()
        .scroll(ScrollSpec::default())
        .child(items)
}

fn tab(view: View, label: &'static str, key: &'static str, active: View) -> El {
    let selected = view == active;
    item(selected)
        .key(key)
        .role("tab")
        .label(label)
        .press_on_return()
        .child(caption(label, if selected { INK } else { MUTED }))
        .on_press(move |s: &mut State, tx: &mut Tx| s.home.switch_archive_view(view, tx))
}

fn tabs(active: View) -> El {
    row()
        .items_center()
        .gap(4.)
        .child(tab(View::Archive, "Archive", "archive-tab-archive", active))
        .child(tab(
            View::AgentSessions,
            "Agent sessions",
            "archive-tab-agents",
            active,
        ))
}

enum First {
    Archive(crate::runtime::mutations::archive::Target),
    Agent(AcpAgentId, ResumeId),
}

fn status(m: &Model, agents: bool, enabled: bool) -> &'static str {
    if agents {
        if matches!(m.archive.sessions, crate::ui::Load::Pending(_)) {
            "Loading…"
        } else if matches!(m.archive.opening, crate::ui::Load::Pending(_)) {
            "Opening…"
        } else if matches!(m.archive.deleting, crate::ui::Load::Pending(_)) {
            "Updating…"
        } else if enabled {
            ""
        } else {
            "Read only"
        }
    } else if m.archive.pending() {
        "Reopening…"
    } else if enabled {
        ""
    } else {
        "Read only"
    }
}

fn header(project: &str, status: &str) -> El {
    row()
        .items_center()
        .gap(8.)
        .px(6.)
        .child(caption("Archive", INK))
        .child(caption(project, MUTED).min_w(0.).shrink().truncate())
        .child(spacer())
        .child(caption(status, MUTED))
        .child(
            crate::ui::button(
                "Close archive",
                crate::ui::glyphs::Glyph::Close.or(&crate::ui::CLOSE),
            )
            .role("button")
            .press_on_return()
            .on_press(|s: &mut State, tx: &mut Tx| s.home.dismiss_archive(tx)),
        )
}

pub(super) fn popup(m: &Model, width: f32, height: f32) -> El {
    let w = WIDTH.min((width - 2. * MARGIN).max(0.));
    let mut menu = menu_surface()
        .key("project-archive")
        .role("dialog")
        .label("Project archive")
        .absolute((width - w) / 2., MARGIN)
        .w(w)
        .max_h(HEIGHT.min((height - 2. * MARGIN).max(0.)))
        .padding(MARGIN)
        .gap(6.);
    if m.archive.confirmation.is_some() {
        return switcher::overlay_menu(confirmation(m, menu), width, height);
    }
    let Some((source, rows)) = m.archive_rows() else {
        return switcher::overlay_menu(
            menu.child(caption("Project unavailable", MUTED)),
            width,
            height,
        );
    };
    let project = m.group().map_or("", |g| g.name.as_str());
    let enabled = m.can_reopen();
    let agents = m.archive.view == View::AgentSessions;
    let first = if agents {
        if enabled {
            agent_sessions::first(m).map(|(_, agent, session)| First::Agent(agent, session))
        } else {
            None
        }
    } else {
        rows.first()
            .and_then(|r| r.detail(&source).2)
            .filter(|_| enabled)
            .map(First::Archive)
    };
    let first_key = match &first {
        Some(First::Agent(..)) => "agent-session-open-0",
        _ => FIRST,
    };
    let field = text_input(&m.archive.query, TextStyle::new(14., 400.).lh(20.))
        .key(FIND)
        .label(FIND)
        .single_line()
        .h(36.)
        .py(8.)
        .px(10.)
        .radius(6.)
        .fill(crate::ui::theme::wash().alpha(0.06))
        .color(crate::ui::theme::color(INK))
        .placeholder(
            if agents {
                "Search agent sessions…"
            } else {
                "Search archived sessions and chats…"
            },
            crate::ui::theme::color(MUTED),
        )
        .on_edit(|s: &mut State| s.home.archive.edit())
        .on_input_key(move |s: &mut State, event, tx: &mut Tx| {
            match event.key {
                Key::Enter => match &first {
                    Some(First::Archive(target)) => s.home.reopen(*target),
                    Some(First::Agent(agent, session)) => {
                        s.home.open_agent_session(*agent, session.clone());
                    }
                    None => {}
                },
                Key::Down if first.is_some() => tx.focus(first_key, false),
                _ => return false,
            }
            true
        });
    let status = status(m, agents, enabled);
    menu = menu
        .child(header(project, status))
        .child(tabs(m.archive.view))
        .child(field);
    if agents {
        menu = menu.child(agent_sessions::agents(m));
    }
    if let Some(message) = m.archive.error() {
        menu = menu.child(caption(message, SECONDARY).role("alert").wrap());
    }
    menu = menu.child(if agents {
        agent_sessions::list(m, enabled, m.archive.query.text.trim())
    } else {
        list(source, rows, enabled, m.archive.query.text.trim())
    });
    switcher::overlay_menu(menu, width, height)
}

fn confirmation(m: &Model, mut menu: El) -> El {
    let Some(confirm) = &m.archive.confirmation else {
        return menu;
    };
    menu = menu
        .child(caption(&confirm.title, INK).wrap())
        .child(caption(&confirm.detail, MUTED).wrap());
    if let Some(reason) = m.archive.error() {
        menu = menu.child(caption(reason, SECONDARY).role("alert").wrap());
    }
    let buttons = if m.archive.pending() {
        row().child(caption("Updating…", MUTED))
    } else {
        row()
            .w_full()
            .items_center()
            .gap(8.)
            .child(spacer())
            .child(
                item(false)
                    .key(CANCEL)
                    .role("button")
                    .label("Cancel")
                    .press_on_return()
                    .child(caption("Cancel", INK))
                    .on_press(|s: &mut State, tx: &mut Tx| s.home.dismiss_archive(tx)),
            )
            .child(
                item(false)
                    .key("archive-confirm")
                    .role("button")
                    .label(confirm.accept)
                    .press_on_return()
                    .child(caption(confirm.accept, INK))
                    .on_press(|s: &mut State| s.home.confirm_archive()),
            )
    };
    menu.child(buttons)
}
