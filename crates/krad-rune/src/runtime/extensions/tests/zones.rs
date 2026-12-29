use super::*;

const TERMINAL: TerminalId = TerminalId(7);

fn with_zones() -> String {
    format!(
        r#"{MANIFEST}
[[contributes.view]]
id = "containers"
title = "Containers"
zone = "sidebar"
icon = "layers"

[[contributes.view]]
id = "container"
title = "Container"
zone = "file_tab"

[[contributes.view]]
id = "aside"
title = "Aside"
zone = "side_panel"
"#
    )
}

fn main() -> EnvironmentName {
    EnvironmentName::new("main".into())
}

fn tab(view: &str, instance: Option<&str>) -> ExtensionTab {
    ExtensionTab {
        extension: "presence".to_owned(),
        view: view.to_owned(),
        instance: instance.map(str::to_owned),
    }
}

fn sidebar(rig: &Rig) -> String {
    match rig.host.docked_view(Dock::Sidebar) {
        None => "closed".to_owned(),
        Some((_, title, Content::Loading)) => format!("{title}: loading"),
        Some((_, title, Content::Shown(view))) => format!("{title}: {}", view.root_text()),
        Some((_, title, Content::Failed(problem))) => format!("{title}: failed {problem}"),
    }
}

fn answer_view(program: &mut Fake, view: &str) -> TestResult {
    let asked = program.read_method("view/render")?;
    assert_eq!(asked["params"]["view"], view);
    program.send(json!({"id": asked["id"], "result": words(view)}))
}

#[test]
fn a_sidebar_view_is_shown_remembered_and_kept_until_the_user_leaves_it() -> TestResult {
    let mut rig = Rig::with(&with_zones())?;
    let mut program = rig.running()?;
    let items = rig.host.dock_items(Dock::Sidebar);
    assert_eq!(items.len(), 1);
    assert!(!items[0].is_shown);
    rig.host.press_item(&items[0].extension, &items[0].view)?;
    assert_eq!(sidebar(&rig), "Containers: loading");
    answer_view(&mut program, "containers")?;
    rig.until("the view", |rig| sidebar(rig) == "Containers: containers")?;
    assert!(rig.host.dock_items(Dock::Sidebar)[0].is_shown);
    let shown = ShownExtensionViews {
        sidebar: Some(tab("containers", None)),
        side_panel: None,
    };
    let environment = main();
    assert!(rig
        .effects
        .contains(&Effect::ShowDocked(Dock::Sidebar, environment.clone())));
    assert!(rig
        .effects
        .contains(&Effect::RememberViews { environment, shown }));
    rig.host.hide_docked(Dock::Sidebar);
    assert_eq!(sidebar(&rig), "closed");
    rig.poll();
    let forgotten = Effect::RememberViews {
        environment: main(),
        shown: ShownExtensionViews::default(),
    };
    assert_eq!(rig.effects.last(), Some(&forgotten));
    rig.host.press_item(&items[0].extension, &items[0].view)?;
    assert_eq!(sidebar(&rig), "Containers: containers", "it was kept");
    Ok(())
}

#[test]
fn a_saved_sidebar_view_comes_back_when_the_app_opens() -> TestResult {
    let mut rig = Rig::with(&with_zones())?;
    rig.world.places[0].shown.sidebar = Some(tab("containers", None));
    let mut program = rig.running()?;
    rig.until("the saved view", |rig| {
        sidebar(rig) == "Containers: loading"
    })?;
    answer_view(&mut program, "containers")?;
    rig.until("the view", |rig| sidebar(rig) == "Containers: containers")?;
    Ok(())
}

#[test]
fn a_tab_view_lives_as_long_as_its_tab() -> TestResult {
    let mut rig = Rig::with(&with_zones())?;
    let mut program = rig.running()?;
    let wanted = json!({"view": "container", "instance": "web", "title": "web"});
    program.ask(1, "view/open", &wanted)?;
    let opened = Effect::OpenTab {
        environment: main(),
        tab: tab("container", Some("web")),
        title: "web".to_owned(),
    };
    rig.until("the tab to be asked for", |rig| {
        rig.effects.contains(&opened)
    })?;
    assert!(rig.host.tab_view(TERMINAL).is_none());
    rig.world.places[0].tabs = vec![TabPlace {
        terminal: TERMINAL,
        tab: tab("container", Some("web")),
        title: "web".to_owned(),
    }];
    rig.until("the tab to be adopted", |rig| {
        rig.host.tab_view(TERMINAL).is_some()
    })?;
    answer_view(&mut program, "container")?;
    program.ask(2, "view/open", &wanted)?;
    let environment = main();
    let shown = Effect::ShowTab {
        environment: environment.clone(),
        terminal: TERMINAL,
    };
    rig.until("the open tab to be shown", |rig| {
        rig.effects.contains(&shown)
    })?;
    program.ask(
        3,
        "view/close",
        &json!({"view": "container", "instance": "web"}),
    )?;
    let closed = Effect::CloseTab {
        environment,
        terminal: TERMINAL,
    };
    rig.until("the tab to be closed", |rig| rig.effects.contains(&closed))?;
    rig.world.places[0].tabs.clear();
    rig.until("the view to go", |rig| {
        rig.host.tab_view(TERMINAL).is_none()
    })?;
    assert_eq!(
        program.read_method("view/closed")?["params"]["instance"],
        "web"
    );
    Ok(())
}

#[test]
fn a_list_asks_its_program_for_the_rows_on_screen() -> TestResult {
    let mut rig = Rig::with(&with_zones())?;
    let mut program = rig.running()?;
    rig.host
        .press_item(&"presence".parse()?, &"containers".parse()?)?;
    let asked = program.read_method("view/render")?;
    let list = json!({"key": "images", "type": "list", "count": 2});
    program.send(json!({"id": asked["id"], "result": list}))?;
    let rows = std::thread::spawn(move || {
        let mut answer = || -> TestResult {
            let asked = program.read_method("view/rows")?;
            assert_eq!(asked["params"]["node"], "images");
            assert_eq!(
                (&asked["params"]["start"], &asked["params"]["end"]),
                (&json!(0), &json!(2))
            );
            let rows = json!([{"node": words("nginx")}]);
            program.send(json!({"id": asked["id"], "result": {"kind": "list", "rows": rows}}))
        };
        answer()
            .map_err(|error| error.to_string())
            .map(|()| program)
    });
    rig.until("the rows", |rig| {
        let id = rig.host.docked_view(Dock::Sidebar).map(|(id, ..)| id);
        id.and_then(|id| rig.host.view(id))
            .is_some_and(|view| view.has_row("images", 0))
    })?;
    rows.join().map_err(|_| "the program panicked")??;
    Ok(())
}

#[test]
fn a_side_panel_view_is_remembered_and_comes_back_without_opening_the_panel() -> TestResult {
    let mut rig = Rig::with(&with_zones())?;
    let mut program = rig.running()?;
    program.ask(1, "view/open", &json!({"view": "aside"}))?;
    let environment = main();
    let opened = Effect::ShowDocked(Dock::SidePanel, environment.clone());
    rig.until("the view", |rig| rig.effects.contains(&opened))?;
    assert_eq!(program.read_answer(1)?["result"], json!({}));
    let shown = ShownExtensionViews {
        sidebar: None,
        side_panel: Some(tab("aside", None)),
    };
    let remembered = Effect::RememberViews {
        environment,
        shown: shown.clone(),
    };
    assert!(rig.effects.contains(&remembered));
    let mut later = Rig::with(&with_zones())?;
    later.world.places[0].shown = shown;
    let _program = later.running()?;
    later.until("the saved view", |rig| {
        rig.host.docked_view(Dock::SidePanel).is_some()
    })?;
    assert!(!later.effects.contains(&opened));
    Ok(())
}
