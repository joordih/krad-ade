use super::support::{TestResult, ENVIRONMENT, LEAD};
use futures::executor::block_on;
use futures::StreamExt as _;
use krad_agents::{run_cli, terminal_env, Caller, Response, TerminalHandle, ToolCatalog};
use krad_domain::TerminalId;
use krad_runtime::RuntimeHandle;
use serde_json::{json, Value};
use std::error::Error;
use std::io::{BufRead as _, BufReader, Write as _};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

const SERVED_BY: &str = "tools::the_tools_server_of_a_chat";
const NO_BUS: &str = "the runtime serves no bus";
const NO_PIPE: &str = "the tools server has no pipe";
const NO_ANSWER: &str = "the tools server ended without an answer";

#[test]
#[ignore = "the other tests run it as the tools server of a chat"]
fn the_tools_server_of_a_chat() {
    assert_eq!(run_cli(&["mcp".to_owned()]), 0);
}

pub(super) struct Tools {
    server: Child,
    asked: ChildStdin,
    answers: BufReader<ChildStdout>,
}

impl Drop for Tools {
    fn drop(&mut self) {
        drop(self.server.kill());
        drop(self.server.wait());
    }
}

pub(super) struct Answer {
    pub(super) text: String,
    pub(super) failed: bool,
}

impl Answer {
    pub(super) fn worker(&self) -> Result<u64, Box<dyn Error>> {
        self.text
            .split(|character: char| !character.is_ascii_digit())
            .find(|digits| !digits.is_empty())
            .and_then(|digits| digits.parse().ok())
            .filter(|_| !self.failed)
            .ok_or_else(|| format!("no subagent started: {}", self.text).into())
    }
}

impl Tools {
    pub(super) fn of_the_lead(runtime: &RuntimeHandle) -> Result<Self, Box<dyn Error>> {
        Self::of(runtime, LEAD)
    }

    pub(super) fn of(runtime: &RuntimeHandle, chat: TerminalId) -> Result<Self, Box<dyn Error>> {
        let caller = Caller::Terminal(TerminalHandle {
            environment: ENVIRONMENT.to_owned(),
            terminal: chat.0,
        });
        let bus = runtime.bus().ok_or(NO_BUS)?;
        let mut server = Command::new(std::env::current_exe()?)
            .args(["--exact", SERVED_BY, "--ignored", "--nocapture"])
            .envs(terminal_env(&bus.endpoint, &caller))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let asked = server.stdin.take().ok_or(NO_PIPE)?;
        let answers = BufReader::new(server.stdout.take().ok_or(NO_PIPE)?);
        Ok(Self {
            server,
            asked,
            answers,
        })
    }

    pub(super) fn ask(&mut self, method: &str, params: &Value) -> Result<Value, Box<dyn Error>> {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        writeln!(self.asked, "{request}")?;
        self.asked.flush()?;
        let mut line = String::new();
        while self.answers.read_line(&mut line)? > 0 {
            let start = line.find("{\"").unwrap_or(line.len());
            if let Ok(answer) = serde_json::from_str::<Value>(&line[start..]) {
                return Ok(answer);
            }
            line.clear();
        }
        Err(NO_ANSWER.into())
    }

    pub(super) fn call(&mut self, tool: &str, given: &Value) -> Result<Answer, Box<dyn Error>> {
        let called = self.ask("tools/call", &json!({"name": tool, "arguments": given}))?;
        let result = &called["result"];
        Ok(Answer {
            text: result["content"][0]["text"]
                .as_str()
                .ok_or_else(|| format!("{tool} was refused: {called}"))?
                .to_owned(),
            failed: result["isError"] == json!(true),
        })
    }
}

#[test]
fn the_server_offers_a_free_role_and_a_way_to_stop_a_subagent() -> TestResult {
    let runtime = super::support::Lead::start("offers")?;
    let mut tools = Tools::of_the_lead(&runtime.handle)?;
    let mut delegations = runtime.handle.delegate_bus();
    let app = std::thread::spawn(move || {
        block_on(delegations.next()).is_some_and(|asked| {
            asked
                .reply
                .send(Response::Tools(ToolCatalog::default()))
                .is_ok()
        })
    });
    let listed = tools.ask("tools/list", &json!({}))?;
    assert!(app.join().is_ok_and(|told| told));
    let schema = |name: &str| {
        listed["result"]["tools"]
            .as_array()
            .and_then(|tools| tools.iter().find(|tool| tool["name"] == name))
            .map_or_default(|tool| tool["inputSchema"].clone())
    };
    let spawn = schema("agent_spawn");
    assert_eq!(spawn["properties"]["role"]["type"], json!("string"));
    assert_eq!(spawn["properties"]["role"].get("enum"), None);
    assert_eq!(spawn["required"], json!(["task"]));
    let close = schema("agent_close");
    assert_eq!(close["properties"]["stop"]["type"], json!("boolean"));
    assert_eq!(close["required"], json!(["id"]));
    Ok(())
}
