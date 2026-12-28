use super::*;
use krad_domain::{PromptForm, PromptText};

const TERMINAL: TerminalId = TerminalId(9);
const PERMISSION: &str = r#"
[program]
permissions = ["terminals"]"#;

fn allowed() -> Result<Rig, Box<dyn std::error::Error>> {
    let mut rig = Rig::with(&MANIFEST.replace("\n[program]", PERMISSION))?;
    rig.world.active_root = Some(PathBuf::from("/code/api"));
    Ok(rig)
}

fn opened(rig: &Rig) -> Vec<(TerminalHandle, TerminalRequest, TerminalSpot)> {
    let effects = rig.effects.iter().filter_map(|effect| match effect {
        Effect::OpenTerminal {
            handle,
            request,
            spot,
        } => Some((*handle, (**request).clone(), *spot)),
        _ => None,
    });
    effects.collect()
}

fn asked(rig: &Rig) -> Vec<(QuestionId, PromptSpec)> {
    let effects = rig.effects.iter().filter_map(|effect| match effect {
        Effect::Ask { question, spec } => Some((*question, (**spec).clone())),
        _ => None,
    });
    effects.collect()
}

fn typed(rig: &Rig) -> Vec<(TerminalId, &str)> {
    let effects = rig.effects.iter().filter_map(|effect| match effect {
        Effect::WriteTerminal { terminal, text, .. } => Some((*terminal, text.as_str())),
        _ => None,
    });
    effects.collect()
}

fn ask_next(
    rig: &mut Rig,
    program: &mut Fake,
    id: i64,
    method: &str,
    params: &Value,
) -> Result<(QuestionId, PromptSpec), Box<dyn std::error::Error>> {
    let before = asked(rig).len();
    program.ask(id, method, params)?;
    rig.until("the question", |rig| asked(rig).len() > before)?;
    Ok(asked(rig).pop().ok_or("no question")?)
}

#[test]
fn a_program_opens_a_terminal_types_in_it_and_only_in_its_own() -> TestResult {
    let mut rig = allowed()?;
    let mut program = rig.running()?;
    let command = json!({"program": "docker", "args": ["exec", "-it", "web", "sh"]});
    let wanted = json!({"title": "shell\u{202e}", "command": command, "cwd": "web"});
    program.ask(1, "terminal/open", &wanted)?;
    rig.until("the terminal", |rig| !opened(rig).is_empty())?;
    let (handle, request, spot) = opened(&rig).pop().ok_or("no terminal")?;
    assert_eq!(spot, TerminalSpot::Session);
    assert_eq!(request.root, Path::new("/code/api"));
    assert_eq!(request.cwd, Path::new("/code/api/web"));
    assert_eq!(request.title, "shell");
    rig.host.terminal_opened(handle, Ok(TERMINAL));
    assert_eq!(program.read_answer(1)?["result"], json!(handle));
    let other = TerminalHandle(handle.0 + 1);
    program.tell("terminal/send", &json!({"terminal": other, "text": "no"}))?;
    program.tell(
        "terminal/send",
        &json!({"terminal": handle, "text": "ls\n"}),
    )?;
    rig.until("the text", |rig| !typed(rig).is_empty())?;
    assert_eq!(typed(&rig), [(TERMINAL, "ls\n")]);
    rig.world.places[0].terminals = vec![TERMINAL];
    rig.poll();
    rig.world.places[0].terminals.clear();
    rig.poll();
    program.tell(
        "terminal/send",
        &json!({"terminal": handle, "text": "late"}),
    )?;
    program.ask(2, "settings/get", &Value::Null)?;
    let answered = std::thread::spawn(move || {
        let answer = program.read_answer(2).map_err(|error| error.to_string());
        answer.map(|_| program)
    });
    rig.until("the last answer", |_| answered.is_finished())?;
    answered.join().map_err(|_| "the program panicked")??;
    assert_eq!(typed(&rig).len(), 1, "a closed terminal takes no text");
    Ok(())
}

#[test]
fn a_terminal_needs_its_permission_and_a_folder_of_the_workspace() -> TestResult {
    let wanted = json!({"title": "shell", "cwd": "/etc"});
    for mut rig in [Rig::new()?, allowed()?] {
        let mut program = rig.running()?;
        program.ask(1, "terminal/open", &wanted)?;
        let refused = std::thread::spawn(move || {
            let answer = program.read_answer(1).map_err(|error| error.to_string());
            answer.map(|answer| (answer, program))
        });
        rig.until("the refusal", |_| refused.is_finished())?;
        let (answer, _program) = refused.join().map_err(|_| "the program panicked")??;
        assert!(answer["error"].is_object());
        assert_eq!(opened(&rig), []);
    }
    Ok(())
}

#[test]
fn questions_are_asked_in_the_app_and_answered_to_the_program() -> TestResult {
    let mut rig = Rig::new()?;
    let mut program = rig.running()?;
    let remove = json!({"title": "Remove it?", "confirm": "Remove", "tone": "error"});
    let (id, spec) = ask_next(&mut rig, &mut program, 1, "window/confirm", &remove)?;
    let asker = krad_domain::PromptAsker::Extension {
        extension: "Presence".to_owned(),
    };
    assert_eq!((spec.title.as_str(), spec.asker), ("Remove it?", asker));
    let PromptForm::Choice { items, .. } = spec.form else {
        return Err("a confirmation offers one choice".into());
    };
    let chosen = PromptReply::Chosen {
        id: items[0].id.clone(),
    };
    rig.host.answered(id, Some(chosen));
    assert_eq!(program.read_answer(1)?["result"], "confirmed");
    let (id, _) = ask_next(&mut rig, &mut program, 2, "window/confirm", &remove)?;
    rig.host.answered(id, None);
    assert_eq!(program.read_answer(2)?["result"], "cancelled");
    let items = json!([{"value": "a", "label": "A"}, {"value": "b", "label": "B"}]);
    let many = json!({"title": "Which?", "items": items, "mode": "many"});
    let (id, _) = ask_next(&mut rig, &mut program, 3, "window/pick", &many)?;
    let ids = vec!["a".to_owned(), "b".to_owned()];
    rig.host.answered(id, Some(PromptReply::Picked { ids }));
    assert_eq!(program.read_answer(3)?["result"], json!(["a", "b"]));
    let name = json!({"title": "Name", "value": "web"});
    let (id, _) = ask_next(&mut rig, &mut program, 4, "window/input", &name)?;
    let text = PromptText::new("api".to_owned());
    rig.host.answered(id, Some(PromptReply::Text { text }));
    assert_eq!(program.read_answer(4)?["result"], "api");
    Ok(())
}

#[test]
fn a_secret_is_never_asked_for_in_a_question() -> TestResult {
    let mut rig = Rig::new()?;
    let mut program = rig.running()?;
    let secret = json!({"title": "Password", "kind": "secret"});
    program.ask(1, "window/input", &secret)?;
    let refused = std::thread::spawn(move || {
        let answer = program.read_answer(1).map_err(|error| error.to_string());
        answer.map(|answer| (answer, program))
    });
    rig.until("the refusal", |_| refused.is_finished())?;
    let (answer, _program) = refused.join().map_err(|_| "the program panicked")??;
    assert!(answer["error"].is_object());
    assert_eq!(asked(&rig), []);
    Ok(())
}

#[test]
fn a_question_is_withdrawn_when_its_program_stops() -> TestResult {
    let mut rig = Rig::new()?;
    let mut program = rig.running()?;
    let remove = json!({"title": "Remove it?", "confirm": "Remove"});
    let (id, _) = ask_next(&mut rig, &mut program, 1, "window/confirm", &remove)?;
    let mut listener = rig.host.listener(id).ok_or("nobody asked")?;
    assert!(matches!(listener.left.try_recv(), Ok(None)));
    rig.host.stop_all();
    assert!(listener.left.try_recv().is_err());
    Ok(())
}
