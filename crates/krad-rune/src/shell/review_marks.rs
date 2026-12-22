use super::{Load, Model};
use crate::{
    runtime::profile::Review,
    ui::tokens::{button, label, SOFT},
    ui::widgets::RED,
    State,
};
use krad_domain::{SessionChanges, SessionId};
use rune::{row, El, Tx};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Mark {
    target: Option<(String, PathBuf, SessionId, PathBuf)>,
    request: Load<()>,
}

impl Model {
    fn session_changes(&self, id: SessionId) -> Option<&SessionChanges> {
        self.group()?
            .reviews
            .iter()
            .find(|review| review.session == Some(id))?
            .changes
            .as_ref()
    }

    fn toggle_reviewed(&mut self) {
        if !self.can_review_changes() || matches!(self.mark.request, Load::Pending(_)) {
            return;
        }
        let Some((env, group)) = self.local_project() else {
            return;
        };
        let Some(id) = self.tab_session().and_then(|s| s.id) else {
            return;
        };
        let Some((base, prints)) = self.detail.review_target() else {
            return;
        };
        let Some(path) = self.detail.changes.selected_path() else {
            return;
        };
        let before = self.session_changes(id);
        if before.is_some_and(|prior| prior.baseline != *base) {
            return;
        }
        let command = krad_protocol::ChangesCommand {
            environment: krad_domain::EnvironmentName::new(env.id.clone()),
            session: id,
            act: krad_protocol::ChangesAct::SetReviewed {
                root: group.root.clone(),
                baseline: base.clone(),
                hunks: prints.to_vec(),
                reviewed: !before.is_some_and(|prior| prior.is_reviewed(prints)),
            },
        };
        self.mark = Mark {
            target: Some((env.id.clone(), group.root.clone(), id, path.to_owned())),
            request: self.bridge.set_reviewed(command),
        };
    }

    pub(super) fn mark_control(&self) -> Option<El> {
        if !self.can_review_changes() || self.local_project().is_none() {
            return None;
        }
        let id = self.tab_session()?.id?;
        let (base, prints) = self.detail.review_target()?;
        let changes = self.session_changes(id);
        if changes.is_some_and(|c| c.baseline != *base) {
            return None;
        }
        let reviewed = changes.is_some_and(|c| c.is_reviewed(prints));
        let title = if reviewed {
            "Mark unreviewed"
        } else {
            "Mark reviewed"
        };
        let mut bar = row()
            .key("session-review-actions")
            .center_y()
            .px(10.)
            .gap(8.)
            .min_h(36.);
        if matches!(self.mark.request, Load::Pending(_)) {
            return Some(bar.child(label("Updating review…", 12., SOFT)));
        }
        bar = bar.child(
            button(title)
                .press_on_return()
                .px(8.)
                .child(label(title, 12., SOFT))
                .on_press(|s: &mut State| s.home.toggle_reviewed()),
        );
        if let (Some((env, root, session, path)), Load::Failed(error)) =
            (&self.mark.target, &self.mark.request)
        {
            if *session == id
                && *env == self.environment()?.id
                && *root == self.group()?.root
                && path == self.detail.changes.selected_path()?
            {
                bar = bar.child(label(error, 12., RED).min_w(0.).shrink().wrap());
            }
        }
        Some(bar)
    }

    pub(super) fn poll_mark(&mut self, tx: &mut Tx) -> bool {
        let changed = self.mark.request.poll(tx);
        if matches!(self.mark.request, Load::Ready(())) {
            self.mark = Mark::default();
        }
        let updates = std::mem::take(&mut self.bridge.marks);
        let received = !updates.is_empty();
        for update in updates {
            self.apply_mark(update);
        }
        changed || received
    }

    fn apply_mark(&mut self, update: crate::runtime::bridge::marks::Changed) {
        let crate::runtime::bridge::marks::Changed {
            environment: name,
            root,
            session: id,
            changes,
        } = update;
        let Load::Ready(profile) = &mut self.profile else {
            return;
        };
        let Some(group) = profile
            .environments
            .iter_mut()
            .find(|env| env.id == name && env.local)
            .and_then(|env| env.groups.iter_mut().find(|g| g.root == root))
        else {
            return;
        };
        let Some(session) = group.sessions.iter().find(|s| s.id == Some(id)) else {
            return;
        };
        if let Some(review) = group.reviews.iter_mut().find(|r| r.session == Some(id)) {
            review.changes = changes;
        } else if changes.is_some() {
            group.reviews.push(Review {
                session: Some(id),
                title: session.title.clone(),
                changes,
                comments: Vec::new(),
            });
        }
    }
}
