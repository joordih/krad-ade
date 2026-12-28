use super::super::mcp::action;
use crate::{
    runtime::connect::{Invite, Place},
    ui::widgets::{label, mono, pixel_art, strip, MUTED, SUB, WHITE},
    State,
};
use qrcode::{Color, QrCode};
use rune::{col, El, Tx};
use std::time::SystemTime;

const SCAN: &str = "Scan it with the camera of your phone, or in Krad for iOS. You can also type the address and the code there.";
const OPEN_HERE: &str = "Open it in your default browser to pair at once, or type the code at the address above in another browser on this computer.";
const OPEN: &str = "Open in browser";
const NOT_OPENED: &str = "Could not open your browser. Open the address and type the code there.";
const EXPIRES: &str = "The code works once, for ten minutes.";
const EXPIRED: &str = "This code expired. Ask for a new one.";
const COPY_CODE: &str = "Copy code";
const QR_SIZE: f32 = 232.;
const QR_QUIET: u8 = 4;
const QR_DARK: u32 = 0x00_00_00;
const QR_LIGHT: u32 = 0xff_ff_ff;

pub(super) struct Shown {
    invite: Invite,
    code: Option<QrCode>,
}

impl From<Invite> for Shown {
    fn from(invite: Invite) -> Self {
        let code = QrCode::new(invite.app_link()).ok();
        Self { invite, code }
    }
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

fn open_button(invite: &Invite) -> El {
    let link = invite.web_link();
    action("connect-open", OPEN).on_press(move |s: &mut State, tx: &mut Tx| {
        if tx.open_url_redacted(&link).is_err() {
            s.home.bridge.report(NOT_OPENED.to_owned());
        }
    })
}

pub(super) fn invite_view(shown: &Shown, place: Place, now: SystemTime) -> El {
    let invite = &shown.invite;
    if now >= SystemTime::from(invite.expires) {
        return label(EXPIRED, 13., SUB)
            .key("connect-expired")
            .wrap()
            .py(16.);
    }
    let (hint, picture, open) = match place {
        Place::Tailnet => (SCAN, shown.code.as_ref().and_then(qr), None),
        Place::ThisComputer => (OPEN_HERE, None, Some(open_button(invite))),
    };
    let code = invite.code.clone();
    let text = col()
        .grow(1.)
        .min_w(0.)
        .gap(12.)
        .child(label(hint, 13., SUB).wrap())
        .child(
            strip(12.)
                .child(mono(invite.code.expose(), 22., WHITE).key("connect-code"))
                .child(
                    action("connect-copy", COPY_CODE)
                        .on_press(move |_: &mut State, tx: &mut Tx| tx.copy(code.expose())),
                )
                .children(open),
        )
        .child(label(EXPIRES, 13., MUTED).wrap());
    strip(24.)
        .key("connect-invite")
        .py(16.)
        .children(picture)
        .child(text)
}
