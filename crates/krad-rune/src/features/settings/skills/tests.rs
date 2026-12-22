use super::*;
use crate::{features::settings::Action, test_support::press};
use krad_domain::Settings;

fn library() -> Model {
    let mut model = Model::sample(Settings::default());
    model.selected = SKILLS;
    model
}

fn shown(model: &Model) -> Vec<&str> {
    let library = &model.library;
    library
        .shown
        .iter()
        .map(|index| library.skills[*index].key.name.as_str())
        .collect()
}

#[test]
fn plugins_gather_what_they_bring_and_switch_it_together() {
    let mut model = library();
    let plugin = model.library.plugins[0].clone();
    assert_eq!(model.library.plugins.len(), 1);
    assert_eq!(plugin.name, "hosting");
    assert_eq!(plugin.contents(), "1 skill · 1 command");
    model.mutate(|settings| set_all(settings, &plugin.keys, false));
    assert!(!plugin.is_enabled(&model.settings));
    assert!(model
        .settings
        .skills
        .is_enabled(&SkillKey::new(SkillKind::Skill, "code-review")));
}

#[test]
fn filters_combine_text_kind_and_harness() {
    let mut model = library();
    assert_eq!(shown(&model).len(), 4);
    model.filter_kind(Some(SkillKind::Skill));
    assert_eq!(shown(&model), ["code-review", "deploy"]);
    model.filter_harness(Some(SkillHarness::Codex));
    assert_eq!(shown(&model), ["code-review"]);
    model.library.query = TextEdit::new("planner");
    model.library.refilter();
    assert_eq!(shown(&model), Vec::<&str>::new());
}

#[test]
fn a_menu_switch_is_saved_at_once_but_never_over_a_draft() -> Result<(), &'static str> {
    let mut model = library();
    let key = SkillKey::new(SkillKind::Skill, "deploy");
    model.save_now(|settings| settings.skills.set_enabled(key.clone(), false));
    let Some(Action::Save(saved)) = model.take_action() else {
        return Err("the switch must be saved");
    };
    assert!(!saved.skills.is_enabled(&key));
    model.save_now(|settings| settings.skills.set_enabled(key.clone(), true));
    assert_eq!(model.take_action(), None);
    Ok(())
}

#[test]
fn the_page_filters_and_switches_rows() {
    let mut state = State::default();
    state.home.settings = Load::Ready(library());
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
    press(&mut rt, "skill-switch-0");
    let key = SkillKey::new(SkillKind::Skill, "code-review");
    let enabled = |rt: &rune::Runtime<State>| {
        rt.state
            .home
            .settings_ref()
            .is_some_and(|model| model.settings.skills.is_enabled(&key))
    };
    assert!(!enabled(&rt));
    press(&mut rt, "skills-kind-Agent");
    rt.settle_all();
    assert!(rt.find("skill-switch-3").is_some());
    assert!(rt.find("skill-switch-0").is_none());
    press(&mut rt, "plugin-switch-0");
    assert!(rt
        .state
        .home
        .settings_ref()
        .is_some_and(|model| !model.library.plugins[0].is_enabled(&model.settings)));
}
