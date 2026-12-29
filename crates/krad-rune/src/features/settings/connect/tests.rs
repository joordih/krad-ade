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
    rt.update(|s, _| edit_settings(s, |m| m.hear_connect(update)));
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

fn asked_for_tailscale(
    rt: &mut rune::Runtime<State>,
) -> Result<Cancellation, Box<dyn std::error::Error>> {
    match actions(rt).as_slice() {
        [Action::Connect(Order::TurnOnTailnet(request))] => Ok(request.clone()),
        other => Err(format!("asked {other:?}").into()),
    }
}

fn ready(rt: &mut rune::Runtime<State>, request: &Cancellation) {
    hear(rt, Update::Ready(request.clone()));
}

fn status(reach: Reach, devices: Vec<PairedDevice>) -> Update {
    Update::Status(Status { reach, devices })
}

fn serving(devices: Vec<PairedDevice>) -> Update {
    status(Reach::Serving(Place::Tailnet, ADDRESS.into()), devices)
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
    press(&mut rt, TAILNET_KEY);
    let request = asked_for_tailscale(&mut rt)?;
    press(&mut rt, LOCAL_KEY);
    assert_eq!(actions(&mut rt), []);
    ready(&mut rt, &request);
    let serve = Action::Connect(Order::ServeTailnet(request));
    assert_eq!(actions(&mut rt), [serve]);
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
    press(&mut rt, TAILNET_KEY);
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
    press(&mut rt, TAILNET_KEY);
    hear(
        &mut rt,
        Update::Failed(Operation::Serving, "Tailscale is turned off".into()),
    );
    assert!(rt.find("connect-problem").is_some());
    press(&mut rt, TAILNET_KEY);
    assert!(rt.find("connect-problem").is_none());
    hear(
        &mut rt,
        status(
            Reach::Waiting(Place::Tailnet, "No network".into()),
            Vec::new(),
        ),
    );
    hear(
        &mut rt,
        Update::Failed(Operation::Serving, "No network".into()),
    );
    assert!(rt.find("connect-waiting").is_some());
    assert!(rt.find("connect-problem").is_none());
    hear(&mut rt, serving(Vec::new()));
    assert!(rt.find("connect-waiting").is_none());
    assert!(rt.find("connect-problem").is_none());
    Ok(())
}

#[test]
fn nothing_is_switched_before_the_status_is_known() {
    let mut rt = page();
    press(&mut rt, TAILNET_KEY);
    press(&mut rt, LOCAL_KEY);
    assert_eq!(actions(&mut rt), []);
}

#[test]
fn a_browser_on_this_computer_is_paired_without_tailscale() -> TestResult {
    const LOCAL: &str = "http://127.0.0.1:7421";
    let mut rt = page();
    hear(&mut rt, status(Reach::Off, Vec::new()));
    press(&mut rt, LOCAL_KEY);
    let turn_on = Action::Connect(Order::TurnOnLocal);
    assert_eq!(actions(&mut rt), [turn_on]);
    let served = Reach::Serving(Place::ThisComputer, LOCAL.into());
    hear(&mut rt, status(served, Vec::new()));
    press(&mut rt, "connect-pair");
    assert_eq!(actions(&mut rt), [Action::Connect(Order::Invite)]);
    hear(
        &mut rt,
        Update::Invited(Invite {
            address: LOCAL.into(),
            machine: None,
            code: "ABCD2345".parse()?,
            expires: (SystemTime::now() + Duration::from_secs(600)).into(),
        }),
    );
    assert!(rt.find("connect-qr").is_none());
    press(&mut rt, "connect-open");
    assert_eq!(
        rt.take_url_requests(),
        ["http://127.0.0.1:7421/#pair=ABCD2345"]
    );
    press(&mut rt, LOCAL_KEY);
    assert_eq!(actions(&mut rt), [Action::Connect(Order::TurnOff)]);
    Ok(())
}

#[test]
fn one_place_replaces_the_other_and_a_refusal_keeps_it() -> TestResult {
    let mut rt = page();
    let local = Reach::Serving(Place::ThisComputer, "http://127.0.0.1:7421".into());
    hear(&mut rt, status(local, Vec::new()));
    press(&mut rt, TAILNET_KEY);
    asked_for_tailscale(&mut rt)?;
    assert!(rt.find("connect-address").is_none());
    hear(
        &mut rt,
        Update::Failed(Operation::Serving, "Tailscale is turned off".into()),
    );
    assert!(rt.find("connect-problem").is_some());
    assert!(rt.find("connect-address").is_some());
    press(&mut rt, LOCAL_KEY);
    assert_eq!(actions(&mut rt), [Action::Connect(Order::TurnOff)]);
    Ok(())
}

#[test]
fn waiting_for_tailscale_survives_other_news_and_can_be_cancelled() -> TestResult {
    let mut rt = page();
    hear(&mut rt, status(Reach::Off, Vec::new()));
    press(&mut rt, TAILNET_KEY);
    let request = asked_for_tailscale(&mut rt)?;
    hear(&mut rt, status(Reach::Off, Vec::new()));
    press(&mut rt, LOCAL_KEY);
    assert_eq!(actions(&mut rt), []);
    press(&mut rt, TAILNET_KEY);
    assert_eq!(
        actions(&mut rt),
        [Action::Connect(Order::CancelTailnet(request))]
    );
    press(&mut rt, TAILNET_KEY);
    assert_eq!(actions(&mut rt), []);
    hear(&mut rt, status(Reach::Off, Vec::new()));
    press(&mut rt, LOCAL_KEY);
    let turn_on_local = Action::Connect(Order::TurnOnLocal);
    assert_eq!(actions(&mut rt), [turn_on_local]);
    Ok(())
}

#[test]
fn cancelling_tailscale_shows_the_local_address_again() -> TestResult {
    let mut rt = page();
    let local = || Reach::Serving(Place::ThisComputer, "http://127.0.0.1:7421".into());
    hear(&mut rt, status(local(), Vec::new()));
    press(&mut rt, TAILNET_KEY);
    let first = asked_for_tailscale(&mut rt)?;
    press(&mut rt, TAILNET_KEY);
    let cancel = Action::Connect(Order::CancelTailnet(first.clone()));
    assert_eq!(actions(&mut rt), [cancel]);
    hear(&mut rt, status(local(), Vec::new()));
    assert!(rt.find("connect-address").is_some());
    press(&mut rt, LOCAL_KEY);
    assert_eq!(actions(&mut rt), [Action::Connect(Order::TurnOff)]);
    hear(&mut rt, status(local(), Vec::new()));
    press(&mut rt, TAILNET_KEY);
    assert_ne!(asked_for_tailscale(&mut rt)?, first);
    Ok(())
}

#[test]
fn tailscale_is_only_served_for_the_request_still_waiting() -> TestResult {
    let mut rt = page();
    hear(&mut rt, status(Reach::Off, Vec::new()));
    press(&mut rt, TAILNET_KEY);
    let first = asked_for_tailscale(&mut rt)?;
    press(&mut rt, TAILNET_KEY);
    let cancel = Action::Connect(Order::CancelTailnet(first.clone()));
    assert_eq!(actions(&mut rt), [cancel]);
    ready(&mut rt, &first);
    assert_eq!(actions(&mut rt), []);
    hear(&mut rt, status(Reach::Off, Vec::new()));
    press(&mut rt, TAILNET_KEY);
    let second = asked_for_tailscale(&mut rt)?;
    ready(&mut rt, &first);
    assert_eq!(actions(&mut rt), []);
    ready(&mut rt, &second);
    let serve = Action::Connect(Order::ServeTailnet(second));
    assert_eq!(actions(&mut rt), [serve]);
    press(&mut rt, TAILNET_KEY);
    press(&mut rt, LOCAL_KEY);
    assert_eq!(actions(&mut rt), []);
    hear(
        &mut rt,
        Update::Failed(Operation::Serving, "The settings were not saved".into()),
    );
    assert!(rt.find("connect-problem").is_some());
    press(&mut rt, TAILNET_KEY);
    asked_for_tailscale(&mut rt)?;
    Ok(())
}

#[test]
fn a_phone_that_cannot_be_removed_does_not_end_the_wait_for_tailscale() -> TestResult {
    let mut rt = page();
    hear(&mut rt, status(Reach::Off, vec![phone()?]));
    press(&mut rt, TAILNET_KEY);
    press(&mut rt, "connect-forget-0");
    assert_eq!(actions(&mut rt).len(), 2);
    let refused = || Update::Failed(Operation::Removing, "The file is in use".into());
    hear(&mut rt, refused());
    assert!(rt.find("connect-remove-problem").is_some());
    press(&mut rt, LOCAL_KEY);
    assert_eq!(actions(&mut rt), []);
    hear(
        &mut rt,
        Update::Failed(Operation::Serving, "Tailscale is turned off".into()),
    );
    assert!(rt.find("connect-remove-problem").is_some());
    assert!(rt.find("connect-problem").is_some());
    press(&mut rt, "connect-forget-0");
    assert!(rt.find("connect-remove-problem").is_none());
    assert!(rt.find("connect-problem").is_some());
    hear(&mut rt, refused());
    press(&mut rt, TAILNET_KEY);
    assert!(rt.find("connect-remove-problem").is_some());
    assert!(rt.find("connect-problem").is_none());
    Ok(())
}

#[test]
fn an_invite_for_a_previous_address_is_ignored() -> TestResult {
    let mut rt = page();
    hear(&mut rt, serving(Vec::new()));
    press(&mut rt, LOCAL_KEY);
    let soon = SystemTime::now() + Duration::from_secs(600);
    hear(&mut rt, invite(soon)?);
    assert!(rt.find("connect-code").is_none());
    hear(
        &mut rt,
        status(
            Reach::Serving(Place::ThisComputer, "http://127.0.0.1:7421".into()),
            Vec::new(),
        ),
    );
    hear(&mut rt, invite(soon)?);
    assert!(rt.find("connect-code").is_none());
    Ok(())
}
