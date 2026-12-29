use super::*;
use krad_domain::agents_api::{
    Caller, ErrorCode, ExtensionToolEffect, ExtensionToolOutcome, LeadHandle, Request, Response,
    TerminalHandle, ToolCatalog,
};
use krad_domain::{CodeTools, ExtensionTools};
use krad_runtime::BusReply;

const TOOLS: &str = r#"

[[contributes.tool]]
name = "list_containers"
description = "List containers"

[[contributes.tool]]
name = "list-containers"
description = "Takes a name already used"

[[contributes.tool]]
name = "restart"
description = "Restart a container"
effect = "destructive"
"#;
const LIST: &str = "ext_presence_list-containers";
const RESTART: &str = "ext_presence_restart";

fn at_rest() -> String {
    format!("{MANIFEST}{TOOLS}").replace("activation = [\"startup\"]", "")
}

fn chat() -> Caller {
    Caller::Terminal(TerminalHandle {
        environment: "main".into(),
        terminal: 7,
    })
}

fn call(name: &str) -> Request {
    Request::ExtensionTool {
        name: name.to_owned(),
        arguments: json!({"all": true}),
    }
}

impl Rig {
    fn agent_asks(&mut self, from: Caller, request: Request) -> Receiver<Response> {
        let (sender, answers) = channel();
        let reply = BusReply::remote(move |response| sender.send(response).is_ok());
        self.host.change(Change::AgentAsked(Box::new(Delegated {
            from,
            request,
            reply,
        })));
        answers
    }

    fn answer(
        &mut self,
        answers: &Receiver<Response>,
    ) -> Result<Response, Box<dyn std::error::Error>> {
        let deadline = Instant::now() + PATIENCE;
        loop {
            self.poll();
            if let Ok(response) = answers.recv_timeout(PAUSE) {
                return Ok(response);
            }
            if Instant::now() > deadline {
                return Err("the agent got no answer".into());
            }
        }
    }

    fn catalog(&mut self) -> Result<ToolCatalog, Box<dyn std::error::Error>> {
        let answers = self.agent_asks(chat(), Request::Tools);
        match self.answer(&answers)? {
            Response::Tools(catalog) => Ok(catalog),
            other => Err(format!("not a catalog: {other:?}").into()),
        }
    }

    fn refusal(
        &mut self,
        from: Caller,
        name: &str,
    ) -> Result<(ErrorCode, String), Box<dyn std::error::Error>> {
        let answers = self.agent_asks(from, call(name));
        match self.answer(&answers)? {
            Response::Error(error) => Ok((error.code, error.message)),
            other => Err(format!("not refused: {other:?}").into()),
        }
    }

    fn allow_tools(&mut self, extensions: ExtensionTools) {
        self.host.change(Change::Settings {
            entries: vec![self.entry.clone()],
            runtimes: ServerRuntimePaths::default(),
            tools: ToolSettings {
                code: CodeTools::Off,
                extensions,
            },
        });
    }
}

#[test]
fn a_catalog_asked_before_the_extensions_are_read_waits_for_them() -> TestResult {
    let mut rig = Rig::with(&at_rest())?;
    let answers = rig.agent_asks(chat(), Request::Tools);
    rig.poll();
    assert!(answers.recv_timeout(PAUSE).is_err());

    rig.allow_tools(ExtensionTools::On);
    let Response::Tools(catalog) = rig.answer(&answers)? else {
        return Err("not a catalog".into());
    };
    let names: Vec<_> = catalog
        .extension_tools
        .iter()
        .map(|tool| (tool.name.as_str(), tool.effect))
        .collect();
    assert_eq!(
        names,
        [
            (LIST, ExtensionToolEffect::ReadOnly),
            (RESTART, ExtensionToolEffect::Destructive)
        ]
    );
    assert_eq!(catalog.extension_tools[0].extension, "Presence");
    assert_eq!(catalog.extension_tools[0].description, "List containers");
    assert_eq!(catalog.code_tools, CodeTools::Off);
    assert!(rig.phases().is_empty(), "listing starts no program");
    Ok(())
}

#[test]
fn tools_turned_off_are_neither_listed_nor_run() -> TestResult {
    let mut rig = Rig::with(&at_rest())?;
    rig.allow_tools(ExtensionTools::Off);
    assert_eq!(rig.catalog()?.extension_tools, []);
    assert_eq!(rig.refusal(chat(), LIST)?.0, ErrorCode::Forbidden);
    assert_eq!(rig.phases(), []);
    Ok(())
}

#[test]
fn an_untrusted_or_unknown_tool_is_refused() -> TestResult {
    let mut rig = Rig::with(&at_rest())?;
    rig.allow_tools(ExtensionTools::On);
    assert_eq!(
        rig.refusal(chat(), "ext_presence_nope")?.0,
        ErrorCode::NotFound
    );
    let elsewhere = Caller::Terminal(TerminalHandle {
        environment: "gone".into(),
        terminal: 7,
    });
    assert_eq!(rig.refusal(elsewhere, LIST)?.0, ErrorCode::NotFound);

    rig.entry.trusted = None;
    rig.allow_tools(ExtensionTools::On);
    assert_eq!(rig.catalog()?.extension_tools, []);
    assert_eq!(rig.refusal(chat(), LIST)?.0, ErrorCode::NotFound);
    Ok(())
}

#[test]
fn a_call_starts_the_program_and_brings_its_answer_back() -> TestResult {
    let mut rig = Rig::with(&at_rest())?;
    rig.allow_tools(ExtensionTools::On);
    let listed = rig.agent_asks(chat(), call(LIST));
    let mut program = rig.program()?;
    let played = std::thread::spawn(move || -> Result<(Fake, Value), String> {
        let mut play = || -> Result<Value, Box<dyn std::error::Error>> {
            program.initialize()?;
            let asked = program.read_method("tool/call")?;
            let lines = json!([{"type": "text", "text": "web"}, {"type": "text", "text": "db"}]);
            program.send(json!({"id": asked["id"], "result": {"content": lines}}))?;
            Ok(asked["params"].clone())
        };
        let params = play().map_err(|error| error.to_string())?;
        Ok((program, params))
    });
    let Response::ExtensionTool(answer) = rig.answer(&listed)? else {
        return Err("the tool was not run".into());
    };
    assert_eq!(answer.text, "web\ndb");
    assert_eq!(answer.outcome, ExtensionToolOutcome::Done);
    let (mut program, params) = played.join().map_err(|_| "the program panicked")??;
    assert_eq!(
        params,
        json!({"tool": "list_containers", "arguments": {"all": true}, "root": "/code/api"})
    );

    let lead = Caller::Lead(LeadHandle {
        environment: "main".into(),
        session: 4,
        chat: None,
    });
    let restarted = rig.agent_asks(lead, call(RESTART));
    rig.poll();
    let asked = program.read_method("tool/call")?;
    assert_eq!(asked["params"]["tool"], "restart");
    assert_eq!(asked["params"]["root"], "/code/api");
    let content = json!([{"type": "text", "text": "no such container"}]);
    program
        .send(json!({"id": asked["id"], "result": {"content": content, "outcome": "failed"}}))?;
    let Response::ExtensionTool(answer) = rig.answer(&restarted)? else {
        return Err("the tool was not run".into());
    };
    assert_eq!(answer.outcome, ExtensionToolOutcome::Failed);
    Ok(())
}

#[test]
fn an_agent_hears_why_the_program_could_not_run_its_tool() -> TestResult {
    let mut rig = Rig::with(&at_rest())?;
    *rig.starter.missing.lock().map_err(|e| e.to_string())? =
        Some(krad_domain::ServerRuntimeId::new("node"));
    rig.allow_tools(ExtensionTools::On);
    let (code, message) = rig.refusal(chat(), LIST)?;
    assert_eq!(code, ErrorCode::Failed);
    assert!(message.contains("node is needed"), "{message}");

    let (code, message) = rig.refusal(chat(), LIST)?;
    assert_eq!(code, ErrorCode::Failed);
    assert!(message.contains("node is needed"), "{message}");
    Ok(())
}

#[test]
fn an_agent_is_told_when_the_program_stops_before_answering() -> TestResult {
    let mut rig = Rig::with(&at_rest())?;
    rig.allow_tools(ExtensionTools::On);
    let answers = rig.agent_asks(chat(), call(LIST));
    let program = rig.program()?;
    rig.configure(Vec::new());
    assert!(matches!(
        rig.answer(&answers)?,
        Response::Error(error) if error.code == ErrorCode::Failed
    ));
    drop(program);
    Ok(())
}

#[test]
fn disabling_tools_during_initialization_refuses_a_queued_call() -> TestResult {
    let mut rig = Rig::with(&at_rest())?;
    rig.allow_tools(ExtensionTools::On);
    let answers = rig.agent_asks(chat(), call(RESTART));
    let mut program = rig.program()?;
    rig.allow_tools(ExtensionTools::Off);
    program.initialize()?;
    assert!(matches!(
        rig.answer(&answers)?,
        Response::Error(error) if error.code == ErrorCode::Forbidden
    ));
    Ok(())
}
