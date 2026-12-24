use super::*;

#[test]
fn the_code_of_a_phone_opens_the_app_at_this_computer() -> Result<(), Box<dyn std::error::Error>> {
    let invite = Invite {
        address: "https://laptop.tailnet.ts.net:7421".into(),
        code: "ABCD2345".parse()?,
        expires: Timestamp::now(),
    };
    assert_eq!(
        invite.app_link(),
        "krad://laptop.tailnet.ts.net:7421/#pair=ABCD2345"
    );
    assert!(!format!("{invite:?}").contains("ABCD2345"));
    Ok(())
}
