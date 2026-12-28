mod invite;

use super::{card, divider, edit_settings, heading_block, mcp::action, Action, Model};
use crate::{
    features::attention::ago,
    runtime::connect::{Invite, Order, Place, Reach, Status, Update},
    ui::widgets::{dot, label, mono, strip, switch, BAD, GOOD, SUB, WHITE},
    State,
};
use invite::{invite_view, Shown};
use krad_domain::PairedDevice;
use rune::{col, El};
use std::time::SystemTime;

const TITLE: &str = "Krad Connect";
const SUBTITLE: &str = "Use the agents of this computer from Krad on your phone or in a browser";
const TAILNET_SWITCH: &str = "Let your phone connect";
const LOCAL_SWITCH: &str = "Open Krad in a browser on this computer";
const TAILNET_OFF: &str = "Needs Tailscale on this computer and on your phone. Turning it on asks Tailscale for an HTTPS certificate and serves this computer to your private network only.";
const TAILNET_ON: &str = "Your private network can reach this computer while Krad is open. It stays awake while an agent works, and for two hours while one waits for you. A Mac with its lid closed and no display still sleeps.";
const TAILNET_INSTEAD: &str = "Needs Tailscale on this computer and on your phone. Turning it on replaces the address for this computer only.";
const LOCAL_OFF: &str = "Serves Krad Web to browsers on this computer only. It needs no Tailscale, and no other device can reach it.";
const LOCAL_ON: &str = "Only browsers on this computer can reach Krad, while Krad is open. It stays awake while an agent works, and for two hours while one waits for you.";
const LOCAL_INSTEAD: &str = "Browsers on this computer can already use the address of your private network. Turning this on disconnects your phones and serves this computer only.";
const UNAVAILABLE: &str = "Krad Connect is not available on Windows yet.";
const TAILNET_STARTING: &str = "Asking Tailscale for a certificate…";
const LOCAL_STARTING: &str = "Starting Krad Web on this computer…";
const TAILNET_STOPPING: &str = "Disconnecting your phones…";
const LOCAL_STOPPING: &str = "Disconnecting your browsers…";
const LOADING: &str = "Checking Krad Connect…";
const RETRYING: &str = "Krad keeps trying to connect.";
const PAIR_PHONE: &str = "Pair a phone";
const PAIR_BROWSER: &str = "Pair a browser";
const NEW_CODE: &str = "New code";
const NO_PHONES: &str = "No phones or browsers paired yet.";
const PHONES: &str = "Paired phones and browsers";
const NEVER_USED: &str = "Not connected yet";
const TAILNET_KEY: &str = "connect-switch";
const LOCAL_KEY: &str = "connect-local-switch";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Switching {
    On(Place),
    Off(Place),
}

#[derive(Default)]
pub(super) struct Phones {
    status: Option<Status>,
    switching: Option<Switching>,
    problem: Option<String>,
    shown: Option<Shown>,
}

impl Phones {
    pub(super) fn apply(&mut self, update: Update) {
        match update {
            Update::Status(status) => {
                let paired = self.status.as_ref().is_some_and(|before| {
                    status.devices.iter().any(|device| {
                        !before.devices.iter().any(|known| {
                            (&known.install, &known.paired_at)
                                == (&device.install, &device.paired_at)
                        })
                    })
                });
                let changed = self
                    .status
                    .as_ref()
                    .is_none_or(|before| before.reach != status.reach);
                if paired || changed || !matches!(status.reach, Reach::Serving(..)) {
                    self.shown = None;
                }
                self.switching = None;
                self.status = Some(status);
            }
            Update::Invited(invite) => {
                if self.switching.is_none()
                    && matches!(self.status.as_ref().map(|status| &status.reach),
                        Some(Reach::Serving(_, address)) if *address == invite.address)
                {
                    self.shown = Some(Shown::from(invite));
                }
            }
            Update::Failed(problem) => {
                self.switching = None;
                let reach = self.status.as_ref().map(|status| &status.reach);
                let reported =
                    matches!(reach, Some(Reach::Waiting(_, reason)) if reason == &problem);
                self.problem = (!reported).then_some(problem);
            }
        }
    }

    fn place(&self) -> Option<Place> {
        self.status.as_ref().and_then(|status| status.reach.place())
    }

    fn is_on(&self, place: Place) -> bool {
        match self.switching {
            Some(Switching::On(to)) => to == place,
            Some(Switching::Off(_)) => false,
            None => self.place() == Some(place),
        }
    }

    fn detail(&self, place: Place) -> &'static str {
        use Place::{Tailnet, ThisComputer};
        match (self.switching, place) {
            (Some(Switching::On(Tailnet)), Tailnet) => return TAILNET_STARTING,
            (Some(Switching::On(ThisComputer)), ThisComputer) => return LOCAL_STARTING,
            (Some(Switching::Off(Tailnet)), Tailnet) => return TAILNET_STOPPING,
            (Some(Switching::Off(ThisComputer)), ThisComputer) => return LOCAL_STOPPING,
            _ => {}
        }
        let Some(status) = &self.status else {
            return LOADING;
        };
        if status.reach == Reach::Unavailable {
            return UNAVAILABLE;
        }
        match (place, status.reach.place()) {
            (Tailnet, None) => TAILNET_OFF,
            (Tailnet, Some(Tailnet)) => TAILNET_ON,
            (Tailnet, Some(ThisComputer)) => TAILNET_INSTEAD,
            (ThisComputer, None) => LOCAL_OFF,
            (ThisComputer, Some(ThisComputer)) => LOCAL_ON,
            (ThisComputer, Some(Tailnet)) => LOCAL_INSTEAD,
        }
    }

    fn can_switch(&self) -> bool {
        self.switching.is_none()
            && self
                .status
                .as_ref()
                .is_some_and(|status| status.reach != Reach::Unavailable)
    }
}

impl Model {
    fn order_connect(&mut self, order: Order) {
        self.connect.problem = None;
        self.queue(Action::Connect(order));
    }

    fn switch_connect(&mut self, place: Place) {
        if !self.live() || !self.connect.can_switch() {
            return;
        }
        let (switching, order) = if self.connect.is_on(place) {
            (Switching::Off(place), Order::TurnOff)
        } else {
            (Switching::On(place), Order::TurnOn(place))
        };
        self.order_connect(order);
        self.connect.switching = Some(switching);
        self.connect.shown = None;
    }
}

fn switch_row(m: &Model, place: Place) -> El {
    let (key, title) = match place {
        Place::ThisComputer => (LOCAL_KEY, LOCAL_SWITCH),
        Place::Tailnet => (TAILNET_KEY, TAILNET_SWITCH),
    };
    let is_on = m.connect.is_on(place);
    let control = switch(is_on, false)
        .key(key)
        .role("switch")
        .checked(is_on)
        .label(title);
    let control = if m.live() && m.connect.can_switch() {
        control
            .focusable(true)
            .press_on_return()
            .on_press(move |s: &mut State| {
                edit_settings(s, |m| m.switch_connect(place));
            })
    } else {
        control.aria_disabled(true)
    };
    strip(24.)
        .min_h(74.)
        .py(16.)
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(2.)
                .child(label(title, 14., WHITE).wrap())
                .child(label(m.connect.detail(place), 13., SUB).wrap()),
        )
        .child(control)
}

fn address_row(m: &Model, place: Place, address: &str) -> El {
    let title = if m.connect.shown.is_some() {
        NEW_CODE
    } else if place == Place::ThisComputer {
        PAIR_BROWSER
    } else {
        PAIR_PHONE
    };
    strip(8.)
        .py(16.)
        .child(dot(GOOD))
        .child(
            mono(address, 13., WHITE)
                .key("connect-address")
                .truncate()
                .grow(1.)
                .min_w(0.),
        )
        .child(action("connect-pair", title).on_press(|s: &mut State| {
            edit_settings(s, |m| m.order_connect(Order::Invite));
        }))
}

fn device_row(m: &Model, index: usize, device: &PairedDevice, now: SystemTime) -> El {
    let used = device.last_used.map_or_else(
        || NEVER_USED.to_owned(),
        |at| match ago(now, at.into()).as_str() {
            "now" => "Last used just now".to_owned(),
            age => format!("Last used {age} ago"),
        },
    );
    let mut line = strip(12.)
        .key(format!("connect-phone-{index}"))
        .py(12.)
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(2.)
                .child(label(&device.device.to_string(), 14., WHITE).truncate())
                .child(label(&used, 13., SUB)),
        );
    if m.live() {
        let install = device.install.clone();
        line = line.child(
            action(format!("connect-forget-{index}"), "Remove").on_press(move |s: &mut State| {
                let install = install.clone();
                edit_settings(s, |m| m.order_connect(Order::Forget(install)));
            }),
        );
    }
    line
}

fn devices_view(m: &Model, devices: &[PairedDevice], now: SystemTime) -> El {
    let mut list = card();
    for (index, device) in devices.iter().enumerate() {
        if index > 0 {
            list = list.child(divider());
        }
        list = list.child(device_row(m, index, device, now));
    }
    if devices.is_empty() {
        list = list.child(label(NO_PHONES, 14., SUB).py(16.));
    }
    col().gap(12.).child(label(PHONES, 15., WHITE)).child(list)
}

fn reach_rows(m: &Model, reach: &Reach, now: SystemTime) -> Vec<El> {
    match reach {
        Reach::Serving(place, address) => {
            let mut rows = vec![divider(), address_row(m, *place, address)];
            if let Some(shown) = &m.connect.shown {
                rows.extend([divider(), invite_view(shown, *place, now)]);
            }
            rows
        }
        Reach::Waiting(_, problem) => {
            let text = format!("{problem}. {RETRYING}");
            vec![label(&text, 13., BAD).key("connect-waiting").wrap().pb(16.)]
        }
        Reach::Off | Reach::Unavailable => Vec::new(),
    }
}

fn place_card(m: &Model, place: Place, now: SystemTime) -> El {
    let reach = m
        .connect
        .status
        .as_ref()
        .map(|status| &status.reach)
        .filter(|reach| m.connect.switching.is_none() && reach.place() == Some(place));
    card()
        .child(switch_row(m, place))
        .children(reach.map_or_default(|reach| reach_rows(m, reach, now)))
}

pub(super) fn view(m: &Model) -> El {
    let now = SystemTime::now();
    let status = m.connect.status.as_ref();
    let problem = m
        .connect
        .problem
        .as_ref()
        .map(|problem| label(problem, 13., BAD).key("connect-problem").wrap());
    let devices = status
        .filter(|status| status.reach != Reach::Unavailable)
        .map(|status| devices_view(m, &status.devices, now));
    col()
        .grow(1.)
        .min_w(0.)
        .gap(16.)
        .child(heading_block(TITLE, SUBTITLE))
        .children(problem)
        .child(place_card(m, Place::Tailnet, now))
        .child(place_card(m, Place::ThisComputer, now))
        .children(devices)
}

#[cfg(debug_assertions)]
impl Model {
    pub(crate) fn sample_connect(&mut self, status: Status, invite: Invite) {
        self.show(crate::shell::SettingsPage::Connect);
        self.connect.apply(Update::Status(status));
        self.connect.apply(Update::Invited(invite));
    }
}

#[cfg(test)]
mod tests;
