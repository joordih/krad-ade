use super::{card, divider, edit_settings, heading_block, mcp::action, Action, Model};
use crate::{
    features::attention::ago,
    runtime::connect::{Invite, Order, Reach, Status, Update},
    ui::widgets::{dot, label, mono, pixel_art, strip, switch, BAD, GOOD, MUTED, SUB, WHITE},
    State,
};
use krad_domain::PairedDevice;
use qrcode::{Color, QrCode};
use rune::{col, El, Tx};
use std::time::SystemTime;

const TITLE: &str = "Krad Connect";
const SUBTITLE: &str = "Use the agents of this computer from Krad on your phone";
const SWITCH: &str = "Let your phone connect";
const OFF: &str = "Needs Tailscale on this computer and on your phone. Turning it on asks Tailscale for an HTTPS certificate and serves this computer to your private network only.";
const ON: &str = "Your private network can reach this computer while Krad is open. It stays awake while an agent works, and for two hours while one waits for you. A Mac with its lid closed and no display still sleeps.";
const UNAVAILABLE: &str = "Krad Connect is not available on Windows yet.";
const STARTING: &str = "Asking Tailscale for a certificate…";
const STOPPING: &str = "Disconnecting your phones…";
const LOADING: &str = "Checking Krad Connect…";
const RETRYING: &str = "Krad keeps trying to connect.";
const PAIR: &str = "Pair a phone";
const NEW_CODE: &str = "New code";
const SCAN: &str = "Scan it with the camera of your phone, or in Krad for iOS. You can also type the address and the code there.";
const EXPIRES: &str = "The code works once, for ten minutes.";
const EXPIRED: &str = "This code expired. Ask for a new one.";
const COPY_CODE: &str = "Copy code";
const NO_PHONES: &str = "No phones paired yet.";
const PHONES: &str = "Paired phones and browsers";
const NEVER_USED: &str = "Not connected yet";
const SWITCH_KEY: &str = "connect-switch";
const QR_SIZE: f32 = 232.;
const QR_QUIET: u8 = 4;
const QR_DARK: u32 = 0x00_00_00;
const QR_LIGHT: u32 = 0xff_ff_ff;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Switching {
    On,
    Off,
}

struct Shown {
    invite: Invite,
    code: Option<QrCode>,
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
                if paired || !matches!(status.reach, Reach::Serving(_)) {
                    self.shown = None;
                }
                self.switching = None;
                self.status = Some(status);
            }
            Update::Invited(invite) => {
                let code = QrCode::new(invite.app_link()).ok();
                self.shown = Some(Shown { invite, code });
            }
            Update::Failed(problem) => {
                self.switching = None;
                self.problem = Some(problem);
            }
        }
    }

    fn is_on(&self) -> bool {
        match self.switching {
            Some(switching) => switching == Switching::On,
            None => self.status.as_ref().is_some_and(|status| {
                matches!(status.reach, Reach::Serving(_) | Reach::Waiting(_))
            }),
        }
    }

    fn detail(&self) -> &str {
        match (self.switching, self.status.as_ref().map(|s| &s.reach)) {
            (Some(Switching::On), _) => STARTING,
            (Some(Switching::Off), _) => STOPPING,
            (None, None) => LOADING,
            (None, Some(Reach::Unavailable)) => UNAVAILABLE,
            (None, Some(Reach::Off)) => OFF,
            (None, Some(Reach::Waiting(_) | Reach::Serving(_))) => ON,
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

    fn switch_connect(&mut self) {
        if !self.live() || !self.connect.can_switch() {
            return;
        }
        let (switching, order) = if self.connect.is_on() {
            (Switching::Off, Order::TurnOff)
        } else {
            (Switching::On, Order::TurnOn)
        };
        self.order_connect(order);
        self.connect.switching = Some(switching);
        self.connect.shown = None;
    }
}

fn switch_row(m: &Model) -> El {
    let is_on = m.connect.is_on();
    let control = switch(is_on, false)
        .key(SWITCH_KEY)
        .role("switch")
        .checked(is_on)
        .label(SWITCH);
    let control = if m.live() && m.connect.can_switch() {
        control
            .focusable(true)
            .press_on_return()
            .on_press(|s: &mut State| edit_settings(s, Model::switch_connect))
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
                .child(label(SWITCH, 14., WHITE).wrap())
                .child(label(m.connect.detail(), 13., SUB).wrap()),
        )
        .child(control)
}

fn address_row(m: &Model, address: &str) -> El {
    let title = if m.connect.shown.is_some() {
        NEW_CODE
    } else {
        PAIR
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

fn qr(code: &QrCode) -> Option<El> {
    let modules = u8::try_from(code.width()).ok()?;
    let columns = modules.checked_add(2 * QR_QUIET)?;
    let drawn = pixel_art(columns, QR_SIZE, |x, y| {
        let inside = |at: u8| at.checked_sub(QR_QUIET).filter(|at| *at < modules);
        let dark = inside(x)
            .zip(inside(y))
            .is_some_and(|(x, y)| code[(usize::from(x), usize::from(y))] == Color::Dark);
        Some(if dark { QR_DARK } else { QR_LIGHT })
    });
    Some(
        drawn
            .key("connect-qr")
            .role("img")
            .label("Pairing code for your phone"),
    )
}

fn invite_view(shown: &Shown, now: SystemTime) -> El {
    let invite = &shown.invite;
    if now >= SystemTime::from(invite.expires) {
        return label(EXPIRED, 13., SUB)
            .key("connect-expired")
            .wrap()
            .py(16.);
    }
    let code = invite.code.clone();
    let text = col()
        .grow(1.)
        .min_w(0.)
        .gap(12.)
        .child(label(SCAN, 13., SUB).wrap())
        .child(
            strip(12.)
                .child(mono(invite.code.expose(), 22., WHITE).key("connect-code"))
                .child(
                    action("connect-copy", COPY_CODE)
                        .on_press(move |_: &mut State, tx: &mut Tx| tx.copy(code.expose())),
                ),
        )
        .child(label(EXPIRES, 13., MUTED).wrap());
    strip(24.)
        .key("connect-invite")
        .py(16.)
        .children(shown.code.as_ref().and_then(qr))
        .child(text)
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

pub(super) fn view(m: &Model) -> El {
    let now = SystemTime::now();
    let mut main = card().child(switch_row(m));
    if let Some(problem) = &m.connect.problem {
        main = main.child(
            label(problem, 13., BAD)
                .key("connect-problem")
                .wrap()
                .pb(16.),
        );
    }
    let status = m.connect.status.as_ref();
    match status.map(|status| &status.reach) {
        Some(Reach::Serving(address)) if m.connect.switching.is_none() => {
            main = main.child(divider()).child(address_row(m, address));
            if let Some(shown) = &m.connect.shown {
                main = main.child(divider()).child(invite_view(shown, now));
            }
        }
        Some(Reach::Waiting(problem)) if m.connect.switching.is_none() => {
            let text = format!("{problem}. {RETRYING}");
            main = main.child(label(&text, 13., BAD).key("connect-waiting").wrap().pb(16.));
        }
        _ => {}
    }
    let devices = status
        .filter(|status| status.reach != Reach::Unavailable)
        .map(|status| devices_view(m, &status.devices, now));
    col()
        .grow(1.)
        .min_w(0.)
        .gap(16.)
        .child(heading_block(TITLE, SUBTITLE))
        .child(main)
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
