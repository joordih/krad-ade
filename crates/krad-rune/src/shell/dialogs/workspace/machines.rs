use super::super::super::content::caption;
use super::{action, choice, Folder, Place};
use crate::{
    runtime::extensions::{HostKind, MachineChoice},
    runtime::profile::Environment,
    shell::{Load, Menu, Model},
    ui::{self, INK, MUTED, SELECTED},
    Page, State,
};
use krad_domain::ExtensionMachine;
use krad_extensions::api::protocol::MachineState;
use rune::{col, row, El, Tx};

const CREATE: &str = "Create workspace";
const CHOICES: &str = "machine-choices";
const LOOKING: &str = "Looking for machines…";
const NONE_FOUND: &str = "No machines found";
const START_FIRST: &str = "Stopped; start it first";
const CHOOSE: &str = "Choose a machine.";
const CANCEL: &str = "Cancel";

pub(super) struct Machines {
    kind: HostKind,
    listed: Load<Vec<MachineChoice>>,
    chosen: Option<ExtensionMachine>,
    created: Load<Environment>,
}

impl Machines {
    pub(super) const fn is_pending(&self) -> bool {
        matches!(self.created, Load::Pending(_))
    }

    fn poll(&mut self, tx: &mut Tx) -> bool {
        let is_listed = self.listed.poll(tx);
        if is_listed {
            self.choose_first();
        }
        self.created.poll(tx) | is_listed
    }

    fn choose_first(&mut self) {
        let Load::Ready(found) = &self.listed else {
            return;
        };
        self.chosen = found
            .iter()
            .find(|choice| choice.state == MachineState::Running)
            .map(|choice| choice.machine.clone());
    }

    #[cfg(test)]
    pub(super) fn show(&mut self, found: Vec<MachineChoice>) {
        self.listed = Load::Ready(found);
        self.choose_first();
    }
}

pub(in crate::shell) fn title(kind: &HostKind) -> String {
    format!("New {} workspace", kind.title)
}

pub(in crate::shell) fn detail(kind: &HostKind) -> String {
    format!("Offered by the {} extension", kind.offered_by)
}

impl Model {
    pub(in crate::shell) fn machine_kinds(&self) -> Vec<HostKind> {
        if self.can_open_folder() {
            self.extensions.host_kinds()
        } else {
            Vec::new()
        }
    }

    pub(in crate::shell) fn choose_machine(&mut self, kind: HostKind, tx: &mut Tx) {
        if !self.can_open_folder() {
            return;
        }
        let machines = Machines {
            listed: self.extensions.list_machines(&kind),
            kind,
            chosen: None,
            created: Load::Idle,
        };
        self.folder = Folder {
            place: Place::Machine(Box::new(machines)),
            ..Folder::default()
        };
        self.menu = Menu::Folder;
        tx.focus(CANCEL, false);
        tx.request_poll();
    }

    fn create_on_machine(&mut self) {
        if !self.can_open_folder() || self.menu != Menu::Folder {
            return;
        }
        let Place::Machine(machines) = &mut self.folder.place else {
            return;
        };
        machines.created = match machines.chosen.clone() {
            Some(machine) => self.bridge.new_machine_workspace(machine),
            None => Load::Failed(CHOOSE.to_owned()),
        };
    }

    pub(super) fn poll_machines(&mut self, tx: &mut Tx) -> bool {
        let Place::Machine(machines) = &mut self.folder.place else {
            return false;
        };
        if !machines.poll(tx) {
            return false;
        }
        if !matches!(machines.created, Load::Ready(_)) {
            return true;
        }
        let Load::Ready(profile) = &mut self.profile else {
            return true;
        };
        let Load::Ready(created) = std::mem::take(&mut machines.created) else {
            return true;
        };
        let known = profile
            .environments
            .iter()
            .position(|env| env.id == created.id);
        let index = known.unwrap_or_else(|| {
            profile.environments.push(created);
            profile.environments.len() - 1
        });
        self.folder = Folder::default();
        if self.menu == Menu::Folder {
            self.navigate(Page::Session);
            self.select_environment(index);
            self.menu = Menu::Closed;
        }
        true
    }
}

fn option(shown: &MachineChoice, chosen: Option<&ExtensionMachine>) -> El {
    let machine = &shown.machine;
    let is_stopped = shown.state == MachineState::Stopped;
    let note = if is_stopped {
        Some(START_FIRST)
    } else {
        shown.detail.as_deref()
    };
    let option = choice(
        format!("machine-{}", machine.id),
        &machine.label,
        chosen == Some(machine),
    )
    .gap(10.)
    .children(note.map(|note| caption(note, MUTED).min_w(0.).shrink().truncate()));
    if is_stopped {
        return option.disabled(true);
    }
    let machine = machine.clone();
    option.on_press(move |s: &mut State| {
        if let Place::Machine(machines) = &mut s.home.folder.place {
            if !machines.is_pending() {
                machines.chosen = Some(machine.clone());
                machines.created = Load::Idle;
            }
        }
    })
}

fn choices(machines: &Machines) -> El {
    let hint = |text: &str| caption(text, MUTED).key(CHOICES).wrap_anywhere();
    match &machines.listed {
        Load::Idle | Load::Pending(_) => hint(LOOKING),
        Load::Failed(problem) => hint(problem).role("alert"),
        Load::Ready(found) if found.is_empty() => hint(NONE_FOUND),
        Load::Ready(found) => col()
            .key(CHOICES)
            .role("radiogroup")
            .label(machines.kind.title.clone())
            .gap(4.)
            .children(
                found
                    .iter()
                    .map(|shown| option(shown, machines.chosen.as_ref())),
            ),
    }
}

pub(super) fn form(machines: &Machines) -> El {
    let mut body = col()
        .key("machine-form")
        .gap(10.)
        .padding(8.)
        .child(caption(&title(&machines.kind), INK))
        .child(choices(machines));
    if let Load::Failed(problem) = &machines.created {
        body = body.child(
            caption(problem, MUTED)
                .key("machine-error")
                .role("alert")
                .wrap_anywhere(),
        );
    }
    if machines.is_pending() {
        return body.child(ui::label("Creating…", MUTED).key("machine-pending"));
    }
    let mut actions = row()
        .key("machine-actions")
        .gap(6.)
        .child(rune::spacer())
        .child(action(CANCEL).on_press(|s: &mut State| s.home.menu = Menu::Closed));
    if machines.chosen.is_some() {
        actions = actions.child(
            action(CREATE)
                .fill(crate::ui::theme::color(SELECTED))
                .on_press(|s: &mut State| s.home.create_on_machine()),
        );
    }
    body.child(actions)
}
