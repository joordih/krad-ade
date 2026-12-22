use super::*;
use crate::test_support;
use krad_domain::{Settings, SkillKey, SkillKind};

fn press(rt: &mut rune::Runtime<State>, key: &str) {
    test_support::press(rt, key);
    rt.settle_all();
    rt.frame(0.);
}

fn runtime() -> rune::Runtime<State> {
    let mut state = State::default();
    state.home.settings = crate::ui::Load::Ready(Preferences::sample(Settings::default()));
    let mut rt = rune::Runtime::new(
        state,
        |s, _| {
            let tools = s.home.detail.tools;
            let bar = row().child(el().grow(1.)).child(button(tools));
            match s.home.settings_ref() {
                Some(preferences) if tools != Tools::Closed => bar.child(menu(
                    tools,
                    Offer {
                        preferences,
                        harness: AgentPreset::ClaudeCode,
                        root: Path::new("/project"),
                    },
                )),
                _ => bar,
            }
        },
        (1200., 800.),
        rune::Env::new(true, 1.),
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

#[test]
fn each_topic_opens_beside_the_menu_and_a_switch_is_saved_at_once() -> Result<(), &'static str> {
    let mut rt = runtime();
    press(&mut rt, TOOLS);
    press(&mut rt, Topic::Skills.key());
    assert!(rt.find("tools-skill-Skill-deploy").is_some());
    assert!(rt.find("tools-skill-Agent-planner").is_none());
    press(&mut rt, "tools-skill-Skill-deploy");
    let settings = rt.state.home.settings_mut().ok_or("no settings")?;
    let Some(crate::features::settings::Action::Save(saved)) = settings.take_action() else {
        return Err("the switch must be saved");
    };
    assert!(!saved
        .skills
        .is_enabled(&SkillKey::new(SkillKind::Skill, "deploy")));
    press(&mut rt, Topic::Plugins.key());
    assert!(rt.find("tools-plugin-0").is_some());
    assert!(rt.find("tools-skill-Skill-deploy").is_none());
    Ok(())
}

#[test]
fn servers_are_added_from_settings() {
    let mut rt = runtime();
    press(&mut rt, TOOLS);
    press(&mut rt, Topic::Mcp.key());
    press(&mut rt, "tools-add-server");
    assert_eq!(rt.state.home.detail.tools, Tools::Closed);
}
