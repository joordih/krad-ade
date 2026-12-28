use super::*;

#[test]
fn the_code_of_a_phone_opens_the_app_at_this_computer() -> Result<(), Box<dyn std::error::Error>> {
    let mut invite = Invite {
        address: "https://laptop.tailnet.ts.net:7421".into(),
        machine: None,
        code: "ABCD2345".parse()?,
        expires: Timestamp::now(),
    };
    assert_eq!(
        invite.app_link(),
        "krad://laptop.tailnet.ts.net:7421/#pair=ABCD2345"
    );
    invite.machine = Some([100, 101, 102, 103].into());
    assert_eq!(
        invite.app_link(),
        "krad://laptop.tailnet.ts.net:7421/#pair=ABCD2345&at=100.101.102.103"
    );
    invite.address = "http://127.0.0.1:7421".into();
    assert_eq!(invite.web_link(), "http://127.0.0.1:7421/#pair=ABCD2345");
    assert!(!format!("{invite:?}").contains("ABCD2345"));
    Ok(())
}
