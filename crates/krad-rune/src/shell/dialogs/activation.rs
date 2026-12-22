use super::super::{
    content::{caption, item, menu_surface},
    workspace::action,
    Load, Menu, Model,
};
use crate::{
    runtime::bridge::activation::Project,
    ui::{INK, MUTED},
    State,
};
use krad_domain::GroupActivation;
use rune::{spacer, El, Tx};

pub(in crate::shell) const TITLE: &str = "Toolchain activation…";
const DONE: &str = "Done";
const WIDTH: f32 = 410.;
const MARGIN: f32 = 12.;

#[derive(Default)]
pub(in crate::shell) struct Picker {
    project: Option<Project>,
    mode: Load<GroupActivation>,
}

impl Model {
    fn activation_project(&self) -> Option<Project> {
        let (env, g) = self.local_project()?;
        if self.bridge.read_only()
            || !self.bridge.connected()
            || self.profile_ready()?.legacy
            || self.bridge.profile_dir.is_none()
            || !crate::features::session::terminal::start::can_activate(&g.root)
        {
            return None;
        }
        Some(Project(env.id.clone(), g.id?, g.root.clone()))
    }
    pub(in crate::shell) fn can_activate(&self) -> bool {
        self.activation_project().is_some()
    }

    pub(in crate::shell) fn open_activation(&mut self, tx: &mut Tx) {
        let Some(project) = self.activation_project() else {
            return;
        };
        self.activation = Picker {
            mode: self.bridge.activation(project.clone(), None),
            project: Some(project),
        };
        self.menu = Menu::Activation;
        tx.focus(DONE, false);
    }

    fn set_activation(&mut self, mode: GroupActivation) {
        let Load::Ready(before) = self.activation.mode else {
            return;
        };
        let Some(project) = self.activation_project() else {
            return;
        };
        if self.menu == Menu::Activation
            && Some(&project) == self.activation.project.as_ref()
            && before != mode
        {
            self.activation.mode = self.bridge.activation(project, Some((before, mode)));
        }
    }

    pub(in crate::shell) fn poll_activation(&mut self, tx: &mut Tx) -> bool {
        if self.menu != Menu::Activation {
            return false;
        }
        if self.activation.project != self.activation_project() {
            self.menu = Menu::Closed;
            return true;
        }
        self.activation.mode.poll(tx)
    }
}

pub(in crate::shell) fn view(m: &Model, width: f32, height: f32) -> El {
    let w = WIDTH.min((width - 2. * MARGIN).max(0.));
    let mut panel = menu_surface()
        .key("activation-dialog")
        .role("dialog")
        .label(TITLE)
        .absolute((width - w) / 2., MARGIN)
        .w(w)
        .max_h((height - 2. * MARGIN).max(0.))
        .padding(MARGIN)
        .gap(6.)
        .child(caption("Activate tools in new terminals", INK));
    if let Some(Project(_, _, root)) = &m.activation.project {
        panel = panel.child(
            caption(&root.display().to_string(), MUTED)
                .key("activation-root")
                .truncate_fade(),
        );
    }
    panel = panel
        .child(caption(
            "Activation can run scripts from this project.",
            MUTED,
        ))
        .child(caption("Enable it only for projects you trust.", MUTED));
    match &m.activation.mode {
        Load::Ready(current) => {
            for mode in GroupActivation::ALL {
                let label = match mode {
                    GroupActivation::Inherit => "Use Settings",
                    GroupActivation::On => "On",
                    GroupActivation::Off => "Off",
                };
                let selected = *current == mode;
                panel = panel.child(
                    item(selected)
                        .key(format!("activation-{label}"))
                        .role("radio")
                        .label(label)
                        .checked(selected)
                        .child(caption(label, INK))
                        .child(spacer())
                        .child(caption(if selected { "✓" } else { "" }, INK))
                        .on_press(move |s: &mut State, _: &mut Tx| s.home.set_activation(mode)),
                );
            }
        }
        Load::Failed(message) => {
            panel = panel.child(caption(message, MUTED).key("activation-error"));
        }
        _ => panel = panel.child(caption("Updating…", MUTED).key("activation-loading")),
    }
    panel.child(action(DONE).on_press(|s: &mut State, _: &mut Tx| s.home.menu = Menu::Closed))
}
