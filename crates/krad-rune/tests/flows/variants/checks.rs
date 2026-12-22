use super::*;

fn projects() -> Mirror {
    let mut data = mirror(&empty());
    data.groups.push(Target {
        id: GroupId(2),
        name: "tools".into(),
        root: "/tools".into(),
    });
    data
}

fn open(rt: &mut Runtime<State>) -> Result<Ticket, Box<dyn std::error::Error>> {
    press(rt, "variant-task");
    Ok(rt
        .state
        .home
        .variants
        .take_task_query()
        .ok_or("missing query")?
        .ticket)
}

#[test]
fn task_choices_ignore_late_answers_and_cannot_follow_a_project_change() -> TestResult {
    let mut rt = scene(1200., false);
    feed(&mut rt, Update::Loaded(vec![projects()]));
    type_prompt(&mut rt, "Compare tasks");
    let old = open(&mut rt)?;
    press(&mut rt, "variant-group-2");
    let current = open(&mut rt)?;
    feed(
        &mut rt,
        Update::Tasks {
            ticket: old,
            result: Ok(krad_domain::cargo_tasks()),
        },
    );
    assert!(rt.find("variant-check-0").is_none());
    press(&mut rt, "start-variant-run");
    assert!(rt.state.home.variants.take_request().is_none());
    feed(
        &mut rt,
        Update::Tasks {
            ticket: current,
            result: Ok(vec![task()]),
        },
    );
    press(&mut rt, "variant-check-0");
    press(&mut rt, "variant-group-2");
    let checks = &rt.state.home.variants.tasks;
    assert_eq!(checks.selection(ENV, GroupId(2)), Ok(Some(task())));
    assert!(checks.selection("elsewhere", GroupId(2)).is_err());
    press(&mut rt, "variant-group-1");
    press(&mut rt, "start-variant-run");
    let request = rt
        .state
        .home
        .variants
        .take_request()
        .ok_or("missing order")?;
    let VariantAct::Run { group, order } = request.command.act else {
        return Err("wrong command".into());
    };
    assert_eq!(group, GroupId(1));
    assert!(order.test.is_none());
    Ok(())
}

#[test]
fn skipping_or_losing_a_task_catalog_clears_the_choice() -> TestResult {
    let mut rt = scene(1200., false);
    feed(&mut rt, Update::Loaded(vec![projects()]));
    let ticket = open(&mut rt)?;
    feed(
        &mut rt,
        Update::Tasks {
            ticket,
            result: Err("Offline".into()),
        },
    );
    press(&mut rt, "variant-skip-test");
    let ticket = open(&mut rt)?;
    feed(
        &mut rt,
        Update::Tasks {
            ticket,
            result: Ok(vec![task(); 3000]),
        },
    );
    assert!(rt.presented("variant-check-2999").is_none());
    press(&mut rt, "variant-check-1");
    let mut changed = projects();
    changed.groups[0].root = "/another-root".into();
    feed(&mut rt, Update::Loaded(vec![changed]));
    assert_eq!(
        rt.state.home.variants.tasks.selection(ENV, GroupId(1)),
        Ok(None)
    );
    let ticket = open(&mut rt)?;
    rt.state.home.variants.set_read_only(LOCKED);
    feed(
        &mut rt,
        Update::Tasks {
            ticket,
            result: Ok(vec![task()]),
        },
    );
    assert_eq!(rt.state.home.variants.tasks.items(), []);
    assert!(rt.find("variant-task").is_none());
    Ok(())
}
