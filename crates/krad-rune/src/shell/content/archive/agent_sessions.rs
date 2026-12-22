use super::{caption, item, Model, CHAT, INK, MARGIN, MUTED, ROW, SECONDARY};
use crate::{ui::tokens::icon, ui::Load, State};
use krad_domain::{AcpAgentId, AcpSession, AcpSessionList, ResumeId};
use rune::{col, row, El, ScrollSpec, Tx};

fn title_of(session: &AcpSession) -> &str {
    session
        .title
        .as_deref()
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .unwrap_or("Untitled session")
}

pub(super) fn visible_sessions<'a>(m: &Model, list: &'a AcpSessionList) -> Vec<&'a AcpSession> {
    let environment = m.environment().map(|env| env.id.as_str());
    let query = m.archive.query.text.trim().to_lowercase();
    list.sessions
        .iter()
        .filter(|session| {
            if environment
                .is_some_and(|environment| m.bridge.resume_in_use(environment, &session.id))
            {
                return false;
            }
            query.is_empty() || title_of(session).to_lowercase().contains(&query)
        })
        .collect()
}

pub(super) fn first(m: &Model) -> Option<(usize, AcpAgentId, ResumeId)> {
    let agent = m.archive.agent?;
    let Load::Ready(list) = &m.archive.sessions else {
        return None;
    };
    if !list.can_open {
        return None;
    }
    visible_sessions(m, list)
        .first()
        .map(|session| (0, agent, session.id.clone()))
}

pub(super) fn agents(m: &Model) -> El {
    let agents = m.archive_agents();
    if agents.is_empty() {
        return caption("No ACP agents available", MUTED)
            .key("archive-agent-none")
            .padding(MARGIN);
    }
    let mut choices = row().key("archive-agent-choices").gap(4.).scroll_x();
    for (id, name) in agents {
        let selected = m.archive.agent == Some(id);
        let button = item(selected)
            .key(format!("agent-session-agent-{}", id.as_str()))
            .role("button")
            .label(name.clone())
            .press_on_return()
            .child(caption(&name, if selected { INK } else { MUTED }))
            .on_press(move |s: &mut State, tx: &mut Tx| {
                s.home.pick_agent_session_agent(id, tx);
            });
        choices = choices.child(button);
    }
    choices
}

pub(super) fn list(m: &Model, enabled: bool, query: &str) -> El {
    if m.archive_agents().is_empty() {
        return col();
    }
    if m.archive.agent.is_none() {
        return caption("Choose an agent", MUTED)
            .key("archive-agent-choose")
            .padding(MARGIN);
    }
    match &m.archive.sessions {
        Load::Idle | Load::Pending(_) => caption("Loading…", MUTED)
            .key("archive-agent-loading")
            .padding(MARGIN),
        Load::Failed(_) => col().key("archive-agent-failed"),
        Load::Ready(list) => {
            let visible = visible_sessions(m, list);
            if visible.is_empty() {
                let used = m.environment().map_or(0, |env| {
                    list.sessions
                        .iter()
                        .filter(|session| m.bridge.resume_in_use(&env.id, &session.id))
                        .count()
                });
                let message = if !query.is_empty() && used < list.sessions.len() {
                    "No matches"
                } else {
                    "No earlier sessions in this project"
                };
                return caption(message, MUTED)
                    .key("archive-agent-empty")
                    .padding(MARGIN);
            }
            let Some(agent) = m.archive.agent else {
                return col();
            };
            let mut rows = col().w_full().gap(4.);
            for (index, session) in visible.into_iter().enumerate() {
                rows = rows.child(entry(
                    index,
                    session,
                    agent,
                    enabled,
                    list.can_open,
                    list.can_delete,
                ));
            }
            col()
                .key(format!("archive-agent-results-{query}"))
                .min_h(0.)
                .shrink()
                .scroll(ScrollSpec::default())
                .child(rows)
        }
    }
}

fn entry(
    index: usize,
    session: &AcpSession,
    agent: AcpAgentId,
    enabled: bool,
    can_open: bool,
    can_delete: bool,
) -> El {
    let title = title_of(session).to_owned();
    let updated = session.updated_at.as_deref().unwrap_or_default().to_owned();
    let subtitle = if updated.is_empty() {
        title.clone()
    } else {
        format!("{title} · {updated}")
    };
    let description = col()
        .min_w(0.)
        .grow(1.)
        .shrink()
        .child(caption(&title, INK).truncate_fade())
        .child(caption(&updated, MUTED).truncate_fade());
    let base = if enabled && can_open {
        item(false)
    } else {
        row().items_center().gap(8.).px(10.)
    };
    let button = base
        .h(ROW)
        .child(icon(CHAT, 16., SECONDARY))
        .child(description);
    let resume = session.id.clone();
    let open = if enabled && can_open {
        button
            .key(format!("agent-session-open-{index}"))
            .role("button")
            .label(format!("Open {subtitle}"))
            .press_on_return()
            .child(caption("Open", SECONDARY))
            .on_press(move |s: &mut State| s.home.open_agent_session(agent, resume.clone()))
    } else {
        button
            .key(format!("agent-session-row-{index}"))
            .label(subtitle)
    };
    if !enabled || !can_delete {
        return open;
    }
    let delete_resume = session.id.clone();
    row()
        .w_full()
        .h(ROW)
        .items_center()
        .gap(4.)
        .child(open.grow(1.).min_w(0.).shrink())
        .child(
            item(false)
                .key(format!("agent-session-delete-{index}"))
                .role("button")
                .label(format!("Delete agent session {title}"))
                .press_on_return()
                .child(caption("Delete", SECONDARY))
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    s.home
                        .ask_delete_agent_session(agent, delete_resume.clone(), &title, tx);
                }),
        )
}
