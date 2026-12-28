use super::{Load, Menu, Model};
use crate::runtime::profile::Session;
use krad_domain::{DividerId, NodeKind, SessionId, SessionPanes, SnapZone, TerminalId, MAX_PANES};
use rune::Tx;

#[derive(Default)]
pub(super) struct Edits {
    pending: Option<Pending>,
    pub(super) error: Option<String>,
}

struct Pending {
    env: String,
    session: SessionId,
    layout: SessionPanes,
    request: Load<()>,
}

#[derive(Clone, Copy)]
pub(super) enum Action {
    Split(SnapZone),
    Join,
}

fn layout(session: &Session) -> SessionPanes {
    let ids = session.panes.iter().map(|p| p.id).collect::<Vec<_>>();
    let Some(saved) = &session.layout else {
        return SessionPanes::single(ids);
    };
    let mut panes = saved.as_ref().clone();
    panes.sync(&ids, &[], None);
    panes
}

impl Edits {
    pub(super) fn pending(&self) -> bool {
        self.pending.is_some()
    }
}

impl Model {
    pub(crate) fn can_edit_panes(&self) -> bool {
        self.can_create()
            && !self.bridge.read_only()
            && self.pane_edits.pending.is_none()
            && !self.creation.pending()
            && self.tab_session().is_some_and(|s| {
                s.placement.is_none()
                    && s.id.is_some()
                    && s.panes.len() > 1
                    && s.panes.iter().all(|p| {
                        matches!(
                            p.kind,
                            NodeKind::Chat | NodeKind::Terminal | NodeKind::Extension
                        ) && !p.cloud
                    })
                    && s.panes
                        .iter()
                        .filter(|p| p.kind == NodeKind::Terminal)
                        .count()
                        <= 1
            })
    }

    pub(super) fn pane_actions(
        &self,
        id: TerminalId,
        width: f32,
        height: f32,
    ) -> Vec<(&'static str, Action)> {
        if !self.can_edit_panes() {
            return Vec::new();
        }
        let Some(session) = self.tab_session() else {
            return Vec::new();
        };
        let panes = layout(session);
        let mut actions = Vec::new();
        if panes.panes.len() < MAX_PANES
            && panes
                .pane_of(id)
                .and_then(|at| panes.pane(at))
                .is_some_and(|p| {
                    p.tabs
                        .iter()
                        .any(|other| *other != id && !self.detail.hidden.contains(other))
                })
        {
            let room = self.session_room(width);
            if let Some(target) = panes.pane_of(id) {
                for (title, zone) in [
                    ("Split right", SnapZone::Right),
                    ("Split below", SnapZone::Bottom),
                ] {
                    let mut candidate = panes.clone();
                    if candidate.snap(id, target, zone).is_ok()
                        && self
                            .detail
                            .fits_layout(session, &candidate.root, room, height)
                    {
                        actions.push((title, Action::Split(zone)));
                    }
                }
            }
        }
        if panes.panes.len() > 1 {
            let title = if self.detail.shell(session).is_some() {
                "Join all tabs"
            } else {
                "Join all chats"
            };
            actions.push((title, Action::Join));
        }
        actions
    }

    pub(super) fn arrange_chats(&mut self, tab: TerminalId, action: Action) {
        self.menu = Menu::Closed;
        if !self.can_edit_panes() {
            return;
        }
        let Some(session) = self.tab_session() else {
            return;
        };
        let before = layout(session);
        let Some(target) = before.pane_of(tab) else {
            return;
        };
        let mut after = before.clone();
        match action {
            Action::Split(zone) => {
                if let Some(active) = self.detail.active(session) {
                    after.show(session.panes[active].id);
                }
                if after.snap(tab, target, zone).is_err() {
                    return;
                }
            }
            Action::Join => {
                after = SessionPanes::single(session.panes.iter().map(|p| p.id).collect());
                after.show(tab);
            }
        }
        self.save_panes(before, after);
    }

    pub(crate) fn resize_chats(&mut self, id: DividerId, ratio: f32) {
        if !self.can_edit_panes() {
            return;
        }
        let Some(session) = self.tab_session() else {
            return;
        };
        let before = layout(session);
        let mut after = before.clone();
        after.resize(id, ratio);
        self.save_panes(before, after);
    }

    fn save_panes(&mut self, before: SessionPanes, after: SessionPanes) {
        if after == before {
            return;
        }
        let Some(session) = self.tab_session().and_then(|s| s.id) else {
            return;
        };
        let Some(env) = self.environment() else {
            return;
        };
        let request = self
            .bridge
            .set_panes(&env.id, session, before, after.clone());
        self.pane_edits.pending = Some(Pending {
            env: env.id.clone(),
            session,
            layout: after,
            request,
        });
        self.pane_edits.error = None;
    }

    pub(super) fn poll_panes(&mut self, tx: &mut Tx) -> bool {
        let Some(pending) = &mut self.pane_edits.pending else {
            return false;
        };
        pending.request.poll(tx);
        if matches!(pending.request, Load::Pending(_)) {
            return false;
        }
        let Some(edit) = self.pane_edits.pending.take() else {
            return false;
        };
        self.detail.pane_preview = None;
        if let Load::Failed(message) = edit.request {
            self.pane_edits.error = Some(message);
            return true;
        }
        self.creation
            .remember_layout(&edit.env, edit.session, &edit.layout);
        if let Load::Ready(profile) = &mut self.profile {
            if let Some(session) = profile
                .environments
                .iter_mut()
                .find(|e| e.id == edit.env)
                .into_iter()
                .flat_map(|e| &mut e.groups)
                .flat_map(|g| &mut g.sessions)
                .find(|s| s.id == Some(edit.session))
            {
                session.layout = Some(Box::new(edit.layout));
            }
        }
        true
    }
}
