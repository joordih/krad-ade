use super::super::{workspace::snapshot, Bridge, Request};
use crate::ui::Load;
use krad_client::InProcess;
use krad_domain::{EnvironmentData, NodeKind, SessionEdit, SessionId, SessionPanes};
use std::sync::mpsc::{channel, Sender};

const STALE: &str = "The session layout changed. Reload the workspace and try again.";

pub(in crate::runtime::bridge) struct Job {
    environment: String,
    id: SessionId,
    before: SessionPanes,
    after: SessionPanes,
    reply: Sender<Result<(), String>>,
}

impl Job {
    pub(in crate::runtime::bridge) fn run(
        self,
        client: &InProcess,
        cache: &mut Vec<EnvironmentData>,
    ) {
        let result = self.apply(client, cache);
        let _ = self.reply.send(result);
    }

    fn local<'a>(&self, all: &'a [EnvironmentData]) -> Result<&'a EnvironmentData, String> {
        all.iter()
            .find(|e| e.name.as_str() == self.environment && e.host.is_local())
            .ok_or_else(|| STALE.into())
    }

    fn apply(&self, client: &InProcess, cache: &mut Vec<EnvironmentData>) -> Result<(), String> {
        let all = snapshot(client)?;
        let env = self.local(&all)?;
        let session = env
            .session(self.id)
            .filter(|s| s.cloud.is_none())
            .ok_or(STALE)?;
        let ids: Vec<_> = session.tiles().collect();
        if ids.iter().any(|id| {
            !env.nodes.iter().any(|n| {
                n.id == *id
                    && matches!(
                        n.kind,
                        NodeKind::Chat | NodeKind::Terminal | NodeKind::Extension
                    )
                    && n.cloud.is_none()
            })
        }) || session
            .panes
            .panes
            .iter()
            .flat_map(|p| &p.tabs)
            .any(|id| !ids.contains(id))
        {
            return Err(STALE.into());
        }
        let mut current = session.panes.clone();
        current.sync(&ids, &[], None);
        if current != self.before
            && !(current.panes.len() == 1
                && self.before.panes.len() == 1
                && current.panes[0].tabs == self.before.panes[0].tabs)
        {
            return Err(STALE.into());
        }
        crate::runtime::mutations::edit(
            client,
            env,
            SessionEdit::SetPanes {
                session: self.id,
                panes: self.after.clone(),
            },
        )?;
        *cache = snapshot(client)?;
        if self
            .local(cache)?
            .session(self.id)
            .is_none_or(|s| s.panes != self.after)
        {
            return Err(STALE.into());
        }
        Ok(())
    }
}

impl Bridge {
    pub(crate) fn set_panes(
        &self,
        environment: &str,
        id: SessionId,
        before: SessionPanes,
        after: SessionPanes,
    ) -> Load<()> {
        let (reply, result) = channel();
        let job = Job {
            environment: environment.into(),
            id,
            before,
            after,
            reply,
        };
        if self.connected()
            && !self.read_only()
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(Request::Panes(Box::new(job))).is_ok())
        {
            Load::Pending(result)
        } else {
            Load::Failed("Runtime unavailable".into())
        }
    }
}
