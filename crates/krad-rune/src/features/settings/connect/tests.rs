use super::*;
use crate::{shell::SettingsPage, test_support::press, ui::Load};
use krad_domain::{PairingPermission, Settings, Timestamp};
use std::time::Duration;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ADDRESS: &str = "https://laptop.tailnet.ts.net:7421";

fn page() -> rune::Runtime<State> {
    let mut model = Model::sample(Settings::default());
    model.show(SettingsPage::Connect);
    let mut state = State::default();
    state.home.settings = Load::Ready(model);
    let mut rt = rune::Runtime::new(
        state,
        |s, _| {
            s.home
                .settings_ref()
                .map_or_else(rune::el, crate::features::settings::view)
        },
        (1200., 1400.),
        rune::Env::new(true, 1.),
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

fn hear(rt: &mut rune::Runtime<State>, update: Update) {
    rt.update(|s, _| edit_settings(s, |m| m.connect.apply(update)));
    rt.frame(0.);
}

fn actions(rt: &mut rune::Runtime<State>) -> Vec<Action> {
    let mut taken = Vec::new();
    rt.update(|s, _| {
        edit_settings(s, |m| {
            taken = std::iter::from_fn(|| m.take_action()).collect();
        });
    });
    taken
}

fn status(reach: Reach, devices: Vec<PairedDevice>) -> Update {
    Update::Status(Status { reach, devices })
}

fn serving(devices: Vec<PairedDevice>) -> Update {
    status(Reach::Serving(ADDRESS.into()), devices)
}

fn invite(expires: SystemTime) -> Result<Update, Box<dyn std::error::Error>> {
    Ok(Update::Invited(Invite {
        address: ADDRESS.into(),
        machine: None,
        code: "ABCD2345".parse()?,
        expires: expires.into(),
    }))
}

fn phone() -> Result<PairedDevice, Box<dyn std::error::Error>> {
    Ok(PairedDevice {
        install: "web-0123456789ab".parse()?,
        device: "My iPhone".parse()?,
        paired_at: Timestamp::now(),
        last_used: None,
        permissions: [PairingPermission::Read].into_iter().collect(),
    })
}

#[test]
fn a_phone_is_paired_with_a_code_and_removed() -> TestResult {
    let mut rt = page();
    hear(&mut rt, status(Reach::Off, Vec::new()));
    assert!(rt.find("connect-pair").is_none());
    press(&mut rt, SWITCH_KEY);
    assert_eq!(actions(&mut rt), [Action::Connect(Order::TurnOn)]);
    press(&mut rt, SWITCH_KEY);
    assert_eq!(actions(&mut rt), []);
    hear(&mut rt, serving(Vec::new()));
    press(&mut rt, "connect-pair");
    assert_eq!(actions(&mut rt), [Action::Connect(Order::Invite)]);
    let soon = SystemTime::now() + Duration::from_secs(600);
    hear(&mut rt, invite(soon)?);
    assert!(rt.find("connect-qr").is_some());
    assert!(rt.find("connect-code").is_some());
    let phone = phone()?;
    hear(&mut rt, serving(vec![phone.clone()]));
    assert!(rt.find("connect-invite").is_none());
    press(&mut rt, "connect-forget-0");
    let forget = Action::Connect(Order::Forget(phone.install));
    assert_eq!(actions(&mut rt), [forget]);
    press(&mut rt, SWITCH_KEY);
    assert_eq!(actions(&mut rt), [Action::Connect(Order::TurnOff)]);
    Ok(())
}

#[test]
fn an_expired_code_and_a_failure_are_explained() -> TestResult {
    let mut rt = page();
    hear(&mut rt, serving(Vec::new()));
    hear(&mut rt, invite(SystemTime::now())?);
    assert!(rt.find("connect-expired").is_some());
    assert!(rt.find("connect-qr").is_none());
    hear(&mut rt, status(Reach::Off, Vec::new()));
    assert!(rt.find("connect-expired").is_none());
    press(&mut rt, SWITCH_KEY);
    hear(&mut rt, Update::Failed("Tailscale is turned off".into()));
    assert!(rt.find("connect-problem").is_some());
    press(&mut rt, SWITCH_KEY);
    assert!(rt.find("connect-problem").is_none());
    hear(
        &mut rt,
        status(Reach::Waiting("No network".into()), Vec::new()),
    );
    assert!(rt.find("connect-waiting").is_some());
    Ok(())
}

#[test]
fn a_computer_that_cannot_be_served_offers_no_switch() {
    let mut rt = page();
    hear(&mut rt, Update::Status(Status::default()));
    press(&mut rt, SWITCH_KEY);
    assert_eq!(actions(&mut rt), []);
}
