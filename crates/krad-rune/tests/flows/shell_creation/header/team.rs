use super::*;
use crate::test_support::press;

#[test]
fn team_orchestration_narrow_effort_and_escape() -> Result<(), Box<dyn std::error::Error>> {
    let Setup { mut rt, .. } = setup()?;
    wait_for_chat(&mut rt);
    rt.update(|s, _| s.home.open_team());
    let mut rt = Runtime::new(
        std::mem::take(&mut rt.state),
        crate::view,
        (420., 980.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    let (panel, _) = rt.presented("team-dialog").ok_or("missing dialog")?;
    press(&mut rt, "team-effort-1");
    for key in [
        "team-effort-1",
        "team-effort-option-1-5",
        "team-options-1",
        "Use in this chat",
    ] {
        let (b, _) = rt.presented(key).ok_or_else(|| format!("missing {key}"))?;
        assert!(
            b[0] >= panel[0] && b[0] + b[2] <= panel[0] + panel[2],
            "{key} {b:?} outside {panel:?}"
        );
    }
    press(&mut rt, "team-effort-option-1-5");
    press(&mut rt, "team-agent-1");
    rt.update(|s, tx| {
        assert!(crate::on_key(
            s,
            &rune::KeyEvent {
                key: rune::Key::Escape,
                mods: rune::Mods::default()
            },
            tx
        ));
    });
    rt.frame(0.);
    assert!(rt.find("team-agent-option-1-1").is_none());
    press(&mut rt, "Use in this chat");
    let team = rt.state.home.chat.team.as_ref().ok_or("missing team")?;
    assert_eq!(team.efforts[1], Some(krad_domain::Effort::Max));
    Ok(())
}

#[test]
fn team_orchestration_from_editor_keeps_the_same_chat() -> Result<(), Box<dyn std::error::Error>> {
    let Setup { mut rt, .. } = setup()?;
    wait_for_chat(&mut rt);
    let chat = rt.state.home.chat_key().ok_or("missing chat")?;
    rt.update(|s, _| s.home.navigate(crate::Page::Editor));
    rt.frame(0.);
    wait_for_chat(&mut rt);
    press(&mut rt, "chat-team");
    press(&mut rt, "team-effort-1");
    press(&mut rt, "team-effort-option-1-2");
    press(&mut rt, "Use in this chat");
    assert_eq!(rt.state.home.page, crate::Page::Editor);
    assert_eq!(rt.state.home.chat_key(), Some(chat));
    let team = rt.state.home.chat.team.as_ref().ok_or("missing team")?;
    assert_eq!(team.efforts[1], Some(krad_domain::Effort::Medium));
    Ok(())
}
