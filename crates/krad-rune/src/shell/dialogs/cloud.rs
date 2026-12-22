pub(in crate::shell) mod transfer;
use super::super::{
    content::{caption, menu_surface},
    workspace::action,
    Load, Menu, Model,
};
use crate::{
    features::palette::{self, Outcome},
    runtime::bridge::cloud::{Action, Report, Target},
    ui::{INK, MUTED, SELECTED},
    State,
};
use krad_domain::EnvironmentName;
use rune::{row, spacer, El, ScrollSpec, Tx};

const WIDTH: f32 = 424.;
const MARGIN: f32 = 14.;
const CANCEL: &str = "Cancel";
const CLOSE: &str = "Close";
const HIDE: &str = "Hide";
const STATUS: &str = "Cloud session status";

impl Action {
    const fn title(self) -> &'static str {
        match self {
            Self::Push => "Push the cloud session's branch",
            Self::Open => "Open a pull request from the cloud session",
            Self::Bring => "Bring the cloud session to local",
        }
    }

    const fn notice(self) -> &'static str {
        match self {
            Self::Push=>"Publish this branch to origin from the cloud runner.",
            Self::Open=>"Publish this branch to origin and create a pull request on the code host.",
            Self::Bring=>"Publish this branch to origin, fetch it locally and create a worktree. The cloud session stays open.",
        }
    }

    const fn confirm(self) -> &'static str {
        match self {
            Self::Push => "Push branch",
            Self::Open => "Push and open request",
            Self::Bring => "Push and bring to local",
        }
    }
}

#[derive(Default)]
pub(in crate::shell) struct Panel {
    selection: Option<(Action, Target)>,
    pub(in crate::shell) result: Load<Report>,
}

impl Model {
    fn cloud_target(&self) -> Option<Target> {
        if self.bridge.read_only() || !self.bridge.connected() {
            return None;
        }
        let (env, group) = self.local_project()?;
        let session = self.tab_session()?;
        let placement = session.placement.as_ref()?;
        let runner = self
            .bridge
            .cloud_runners()
            .iter()
            .find(|r| r.id == placement.runner)?;
        Some(Target {
            environment: EnvironmentName::new(env.id.clone()),
            group: group.id?,
            root: group.root.clone(),
            session: session.id?,
            placement: placement.clone(),
            runner: runner.clone(),
        })
    }

    pub(in crate::shell) fn cloud_controls(&self, menu: &mut palette::Model) {
        self.transfer_controls(menu);
        if !matches!(self.cloud.result, Load::Idle) {
            menu.add_control(STATUS, "Most recent cloud action", "", Outcome::CloudStatus);
        }
        if self.transferring() || matches!(self.cloud.result, Load::Pending(_)) {
            return;
        }
        if let Some(target) = self.cloud_target() {
            for op in [Action::Push, Action::Open, Action::Bring] {
                menu.add_control(op.title(), &target.placement.branch, "", Outcome::Cloud(op));
            }
        }
    }

    pub(in crate::shell) fn open_cloud(&mut self, op: Action, tx: &mut Tx) {
        if matches!(self.cloud.result, Load::Pending(_)) {
            return;
        }
        if let Some(target) = self.cloud_target() {
            self.cloud = Panel {
                selection: Some((op, target)),
                result: Load::Idle,
            };
            self.menu = Menu::Cloud;
            tx.focus(CANCEL, false);
        }
    }

    fn confirm_cloud(&mut self) {
        if self.menu != Menu::Cloud || !matches!(self.cloud.result, Load::Idle) {
            return;
        }
        let Some((op, target)) = &self.cloud.selection else {
            return;
        };
        self.cloud.result = if self.cloud_target().as_ref() == Some(target) {
            self.bridge.cloud_action(target.clone(), *op)
        } else {
            Load::Failed("The selected cloud session changed. Open the command again.".into())
        };
    }

    pub(in crate::shell) fn poll_cloud(&mut self, tx: &mut Tx) -> bool {
        if !self.cloud.result.poll(tx) {
            return false;
        }
        if self.menu == Menu::Cloud {
            tx.focus(CLOSE, false);
        }
        if let (Some((_, target)), Load::Ready(report), Load::Ready(profile)) = (
            &self.cloud.selection,
            &mut self.cloud.result,
            &mut self.profile,
        ) {
            if let Some(group) = report.group.take() {
                if let Some(env) = profile
                    .environments
                    .iter_mut()
                    .find(|e| e.id == target.environment.as_str())
                {
                    if !env
                        .groups
                        .iter()
                        .any(|g| g.root == group.root || g.id == group.id)
                    {
                        env.groups.push(group);
                    }
                }
            }
        }
        true
    }
}

pub(in crate::shell) fn view(m: &Model, width: f32, height: f32) -> El {
    let Some((op, target)) = &m.cloud.selection else {
        return row();
    };
    let w = WIDTH.min((width - 2. * MARGIN).max(0.));
    let panel = menu_surface()
        .key("cloud-dialog")
        .role("dialog")
        .label(op.title())
        .absolute((width - w) / 2., MARGIN)
        .w(w)
        .max_h((height - 2. * MARGIN).max(0.))
        .scroll(ScrollSpec::default())
        .padding(MARGIN)
        .gap(10.)
        .child(caption(op.title(), INK).wrap())
        .child(
            caption(
                &format!(
                    "{} · {}",
                    target.environment.as_str(),
                    target.runner.name.as_str()
                ),
                MUTED,
            )
            .wrap(),
        )
        .child(caption(&target.root.to_string_lossy(), MUTED).wrap())
        .child(caption(&target.placement.branch, INK).wrap());
    let (message, button) = match &m.cloud.result {
        Load::Idle => (op.notice(), CANCEL),
        Load::Pending(_) => ("Waiting for the cloud runner…", HIDE),
        Load::Ready(report) => (report.message.as_str(), CLOSE),
        Load::Failed(error) => (error.as_str(), CLOSE),
    };
    let mut actions = row().gap(6.).child(spacer()).child(
        action(button)
            .press_on_return()
            .on_press(|s: &mut State| s.home.menu = Menu::Closed),
    );
    if matches!(m.cloud.result, Load::Idle) && m.cloud_target().as_ref() == Some(target) {
        actions = actions.child(
            action(op.confirm())
                .fill(crate::ui::theme::color(SELECTED))
                .press_on_return()
                .on_press(|s: &mut State| s.home.confirm_cloud()),
        );
    }
    panel
        .child(
            caption(message, MUTED)
                .key("cloud-result")
                .wrap()
                .selectable(true),
        )
        .child(actions)
}

#[cfg(test)]
mod tests;
