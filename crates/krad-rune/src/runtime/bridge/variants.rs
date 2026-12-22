use super::{Bridge, Request};
use crate::{
    features::variants::{self as live_variants, Model, OpenChanges, Update},
    runtime::profile::Group,
};
use krad_domain::EnvironmentData;
use krad_protocol::Scope;
use std::time::{Duration, Instant};

pub(super) struct Opened {
    target: OpenChanges,
    group: Option<Group>,
}

#[derive(Default)]
pub(super) struct Pending {
    pub(super) updates: Vec<Update>,
    pub(super) opened: Option<Opened>,
    offline: bool,
    deadline: Option<Instant>,
}

pub(super) fn open(
    client: &krad_client::InProcess,
    target: OpenChanges,
    environments: &mut [EnvironmentData],
) -> Opened {
    let group = client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(Duration::from_secs(3))
        .ok()
        .and_then(|snapshot| {
            snapshot
                .environments
                .into_iter()
                .find(|env| env.name.as_str() == target.environment && env.host.is_local())
        })
        .and_then(|env| {
            if !target.root.is_absolute() || env.group(target.group)?.root != target.root {
                return None;
            }
            let stored = environments
                .iter_mut()
                .find(|existing| existing.name == env.name)?;
            stored.clone_from(&env);
            let mut matching = crate::runtime::profile::Environment::from(env)
                .groups
                .into_iter()
                .filter(|group| group.root == target.root);
            let group = matching.next()?;
            matching.next().is_none().then_some(group)
        });
    Opened { target, group }
}

impl Bridge {
    pub(crate) fn poll_variants(
        &mut self,
        model: &mut Model,
        tx: &mut rune::Tx,
    ) -> (bool, Option<(OpenChanges, Option<Group>)>) {
        if let Some(reason) = &self.offline {
            if self.variants.offline {
                return (false, None);
            }
            model.set_read_only(reason.clone());
            self.variants = Pending {
                offline: true,
                ..Default::default()
            };
            return (true, None);
        }
        if !self.connected {
            return (false, None);
        }
        if std::mem::take(&mut self.variants.offline) {
            model.reconnect();
        }
        let now = Instant::now();
        let mut changed = !self.variants.updates.is_empty();
        for update in self.variants.updates.drain(..) {
            if matches!(update, Update::Answered { result: Ok(()), .. }) {
                self.variants.deadline = Some(now + live_variants::CONFIRM_TIMEOUT);
            }
            model.apply(update, now);
        }
        if let Some(deadline) = self.variants.deadline {
            if now >= deadline {
                self.variants.deadline = None;
                model.expire(now);
                changed = true;
            } else {
                tx.wake_after(deadline - now);
            }
        }
        if let Some(query) = model.take_task_query() {
            let ticket = query.ticket;
            if self
                .link
                .as_ref()
                .is_none_or(|link| link.send.send(Request::VariantTasks(query)).is_err())
            {
                model.apply(
                    Update::Tasks {
                        ticket,
                        result: Err("Runtime unavailable".into()),
                    },
                    now,
                );
                changed = true;
            }
        }
        if let Some(request) = model.take_request() {
            let ticket = request.ticket;
            if self
                .link
                .as_ref()
                .is_none_or(|link| link.send.send(Request::Variant(request)).is_err())
            {
                model.apply(
                    Update::Answered {
                        ticket,
                        result: Err("Runtime unavailable".into()),
                    },
                    now,
                );
            }
            changed = true;
        }
        if let Some(target) = model.take_open() {
            if self
                .link
                .as_ref()
                .is_none_or(|link| link.send.send(Request::Worktree(target)).is_err())
            {
                model.set_read_only("Runtime unavailable");
            }
            changed = true;
        }
        (
            changed,
            self.variants
                .opened
                .take()
                .map(|opened| (opened.target, opened.group)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::EnvironmentName;
    use krad_runtime::{Runtime, RuntimeSetup};

    #[test]
    fn opening_changes_checks_workspace_group_and_path_together() -> std::io::Result<()> {
        let mut env = EnvironmentData::empty(EnvironmentName::new("local".into()));
        let root = std::env::temp_dir();
        let group = env.add_group(root.clone(), None);
        let mut setup = RuntimeSetup::default();
        setup.environments.state.environments.push(env.clone());
        let client = krad_client::InProcess::new(Runtime::start(setup)?);
        let mut environments = [env];
        let target = OpenChanges {
            terminal: None,
            environment: "local".into(),
            group,
            root: root.clone(),
        };
        let mut wrong = target.clone();
        wrong.root.push("different");
        assert!(open(&client, wrong, &mut environments).group.is_none());
        let mut wrong = target.clone();
        wrong.environment = "another".into();
        assert!(open(&client, wrong, &mut environments).group.is_none());
        let mut wrong = target.clone();
        wrong.group = krad_domain::GroupId(group.0 + 1);
        assert!(open(&client, wrong, &mut environments).group.is_none());
        assert_eq!(
            open(&client, target, &mut environments)
                .group
                .map(|project| project.root),
            Some(root)
        );
        Ok(())
    }
}
