use super::*;

fn draft() -> Runtime<State> {
    let mut rt = runtime(Page::Kraddie, 1200.);
    press(&mut rt, "person-Second");
    rt.update(|s, _| s.page = Page::Automations);
    rt.frame(0.);
    press(&mut rt, "new-automation");
    for _ in 0..8 {
        rt.frame(0.1);
    }
    press(&mut rt, "new-automation-name");
    type_text(&mut rt, "Audit");
    rt
}

fn refresh(rt: &mut Runtime<State>, names: &[&str]) -> Result<(), Box<dyn std::error::Error>> {
    let mut kraddies = Vec::new();
    for name in names {
        kraddies.push(KraddieState::new(Kraddie::new(
            name.parse()?,
            AgentPreset::Codex,
        )));
    }
    rt.update(move |s, _| {
        s.home.kraddies.apply_snapshot(KraddiesSnapshot {
            opened_at: None,
            kraddies,
            digests: vec![],
        });
    });
    rt.frame(0.);
    Ok(())
}

fn submit(rt: &mut Runtime<State>, expected: &str) {
    press(rt, "create-automation-submit");
    assert!(
        matches!(rt.state.home.kraddies.take_action(), Some(Action::CreateAutomation {kraddie,automation}) if kraddie.as_str()==expected && automation.name.as_str()=="Audit" && automation.switch==Switch::Off)
    );
}

#[test]
fn moving_the_selected_kraddie_keeps_the_owner() -> Result<(), Box<dyn std::error::Error>> {
    let mut rt = draft();
    refresh(&mut rt, &["Second", "Third"])?;
    submit(&mut rt, "second");
    Ok(())
}

#[test]
fn losing_the_owner_requires_a_choice_and_keeps_the_draft() -> Result<(), Box<dyn std::error::Error>>
{
    let mut rt = draft();
    refresh(&mut rt, &["First"])?;
    assert!(rt.find("auto-owner-missing").is_some());
    assert!(rt.find("create-automation-submit").is_none());
    press(&mut rt, "auto-owner-0");
    submit(&mut rt, "first");
    Ok(())
}

#[test]
fn large_grids_and_profiles_only_mount_nearby_routines() -> Result<(), Box<dyn std::error::Error>> {
    for (page, prefix) in [
        (Page::Automations, "first"),
        (Page::Kraddie, "kraddie-routine"),
    ] {
        let mut rt = runtime(page, 1200.);
        let mut records = sample()?.kraddies;
        let template = records[0].routines[0].clone();
        records[0].routines = (1..=7000)
            .map(|id| {
                let mut item = template.clone();
                item.automation.id = AutomationId(id);
                item
            })
            .collect();
        rt.update(move |s, _| {
            s.home.kraddies.live = Some(records);
            s.home.kraddies.tab = 3;
        });
        rt.frame(0.);
        let first = format!("{prefix}-1");
        let (x, y) = rt.find(&first).ok_or("missing first routine")?;
        assert!(rt.find(&format!("{prefix}-100")).is_none());
        assert!(rt.find(&format!("{prefix}-7000")).is_none());
        for _ in 0..12 {
            rt.wheel(x, y, -330.);
            rt.frame(0.1);
        }
        assert!(rt.find(&first).is_none());
    }
    Ok(())
}
