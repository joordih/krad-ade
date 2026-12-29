use super::{Load, Model, Page};

impl Model {
    pub(super) fn poll_variants(&mut self, tx: &mut rune::Tx) -> bool {
        let (mut changed, opened) = self.bridge.poll_variants(&mut self.variants, tx);
        for (workspace, group) in self.variants.take_removed() {
            self.forget_removed_group(&workspace, group.id, &group.root);
            self.forget_group_archive(&workspace, group.id);
        }
        if self.page == Page::Variants && self.bridge.connected() {
            changed |= self.variants.poll_diff(tx);
            if let Some(harness) = self
                .environment()
                .filter(|env| env.local)
                .and_then(|env| self.variants.listing(env))
            {
                self.bridge.request_models(harness);
            }
        }
        let Some((target, group)) = opened else {
            return changed;
        };
        let Load::Ready(profile) = &mut self.profile else {
            return changed;
        };
        let Some(env) = profile
            .environments
            .get_mut(profile.active)
            .filter(|env| env.local && env.id == target.environment && self.page == Page::Variants)
        else {
            return changed;
        };
        let Some(group) = group else {
            self.variants.open_failed();
            return true;
        };
        if !self.variants.enter_worktree(env, &target) {
            self.variants.poll_diff(tx);
            return true;
        }
        let index = env
            .groups
            .iter()
            .position(|existing| existing.root == group.root)
            .unwrap_or(env.groups.len());
        let selected = match target.terminal {
            Some(id) => {
                let Some(position) = locate(&group, id) else {
                    self.variants.open_failed();
                    return true;
                };
                Some(position)
            }
            None => group
                .sessions
                .iter()
                .enumerate()
                .find_map(|(session, item)| {
                    let pane = item.panes.iter().position(|pane| !pane.cloud)?;
                    Some((session, pane))
                }),
        };
        if index == env.groups.len() {
            env.groups.push(group);
        } else {
            env.groups[index] = group;
        }
        self.select_group(index);
        if let Some((session, pane)) = selected {
            self.navigate(Page::Session);
            self.open_session(session);
            self.detail.select_pane(pane);
        } else {
            self.navigate(Page::Editor);
        }
        true
    }
}

fn locate(group: &super::Group, terminal: krad_domain::TerminalId) -> Option<(usize, usize)> {
    group
        .sessions
        .iter()
        .enumerate()
        .find_map(|(index, session)| {
            session
                .panes
                .iter()
                .position(|pane| pane.id == terminal && !pane.cloud)
                .map(|pane| (index, pane))
        })
}

#[cfg(test)]
mod tests {
    use crate::runtime::profile::{Group, Pane, Session};
    use krad_domain::{NodeKind, TerminalId};

    #[test]
    fn diff_targets_the_variant_pane_even_if_another_chat_is_first() {
        let pane = |id, cloud| Pane {
            text_scale: krad_domain::TextScale::default(),
            id: TerminalId(id),
            cloud,
            title: "Chat".into(),
            kind: NodeKind::Chat,
            lines: std::sync::Arc::default(),
            file: None,
            transcript: None,
            extension: None,
        };
        let group = Group {
            sessions: vec![
                Session {
                    panes: vec![pane(1, false)],
                    ..Session::default()
                },
                Session {
                    panes: vec![pane(2, true), pane(3, false)],
                    ..Session::default()
                },
            ],
            ..Group::default()
        };
        assert_eq!(super::locate(&group, TerminalId(3)), Some((1, 1)));
        assert_eq!(super::locate(&group, TerminalId(2)), None);
        assert_eq!(super::locate(&group, TerminalId(9)), None);
    }
}
