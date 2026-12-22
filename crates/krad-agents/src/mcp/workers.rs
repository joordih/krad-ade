use krad_domain::{AgentPreset, AgentTool, ModelId};
use serde::Deserialize;
use serde_json::{json, Value};

use super::Bus;
use crate::cli::{elsewhere, named_agent, render_answer, DEFAULT_READ_LINES};
use crate::protocol::{CloseOrder, CloseTarget, Request, Response, WhenWorking, WorktreeFate};

const ELSEWHERE: &str = "Name of another Krad environment, such as an SSH server, when the user wants the subagent there; leave it out for this one";
const ALWAYS_LOAD: &str = "anthropic/alwaysLoad";
const POLL_SECS: u64 = 1;
const NEEDS_TASK: &str = "agent_spawn needs a task";
const NEEDS_MESSAGE: &str = "agent_send needs a message";
const NEEDS_ID: &str = "This tool needs the id agent_spawn returned";
const INVALID_MODEL: &str = "That is not a model name";
const STILL_WORKING: &str =
    "It is still working. Krad sends you its result in a new message when it finishes.";

const fn description(tool: AgentTool) -> &'static str {
    match tool {
            AgentTool::Spawn => "Start another coding agent as your subagent. Call it as soon as the user asks for a subagent, or for another agent, harness or model to do something, without explaining it first. Returns its id at once; Krad sends you its result in a new message when it finishes.",
            AgentTool::Wait => "Tell whether a subagent has finished, without blocking.",
            AgentTool::Read => "Read the latest lines of a subagent's conversation.",
            AgentTool::Send => "Send a subagent another message, also after it finished.",
            AgentTool::Close => "Close a subagent. One that is still working is left alone.",
            AgentTool::List => "List the agents of this session with their ids and states.",
        }
}

const fn is_read_only(tool: AgentTool) -> bool {
    matches!(tool, AgentTool::Wait | AgentTool::Read | AgentTool::List)
}

fn input(tool: AgentTool) -> (Value, &'static [&'static str]) {
    let id = json!({"type": "integer", "description": "The subagent's id"});
    match tool {
        AgentTool::Spawn => (
            json!({
                "title": {"type": "string", "description": "What it does in a few words, in the user's language; the user sees it as the subagent's name"},
                "task": {"type": "string", "description": "Everything the subagent needs, since it does not see this conversation"},
                "model": {"type": "string", "description": "The model as the user wrote it, such as gpt 6 luna; leave it out when they named none"},
                "agent": {"type": "string", "description": "The harness the user named: claude, codex, opencode, gateway or the id of an ACP agent. Leave it out when they named none: Krad uses the one that offers the model, or yours"},
                "worktree": {"type": "string", "description": "Name of a new git worktree to work in"},
            }),
            &["title", "task"],
        ),
        AgentTool::Wait | AgentTool::Close => (json!({"id": id}), &["id"]),
        AgentTool::Read => (
            json!({"id": id, "lines": {"type": "integer", "minimum": 1}}),
            &["id"],
        ),
        AgentTool::Send => (
            json!({"id": id, "message": {"type": "string"}}),
            &["id", "message"],
        ),
        AgentTool::List => (json!({}), &[]),
    }
}

fn schema(tool: AgentTool) -> Value {
    let (mut properties, required) = input(tool);
    properties["environment"] = json!({"type": "string", "description": ELSEWHERE});
    json!({
        "name": tool.name(),
        "description": description(tool),
        "inputSchema": {"type": "object", "properties": properties, "required": required},
        "annotations": {
            "readOnlyHint": is_read_only(tool),
            "destructiveHint": tool == AgentTool::Close,
        },
        "_meta": {ALWAYS_LOAD: true},
    })
}

#[derive(Default, Deserialize)]
struct Arguments {
    #[serde(default)]
    id: Option<u64>,
    #[serde(default)]
    environment: Option<String>,
    #[serde(default)]
    agent: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    task: String,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    worktree: Option<String>,
    #[serde(default)]
    message: String,
    #[serde(default)]
    lines: Option<usize>,
}

impl Arguments {
    fn id(&self) -> Result<u64, String> {
        self.id.ok_or_else(|| NEEDS_ID.to_owned())
    }

    fn agent(&self) -> Result<Option<AgentPreset>, String> {
        given(self.agent.as_deref())
            .map(|agent| named_agent(Some(agent)))
            .transpose()
    }

    fn model(&self) -> Result<Option<ModelId>, String> {
        given(self.model.as_deref())
            .map(|model| ModelId::spoken(model).ok_or_else(|| INVALID_MODEL.to_owned()))
            .transpose()
    }
}

fn given(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|text| !text.is_empty())
}

fn filled(text: String, missing: &str) -> Result<String, String> {
    if text.trim().is_empty() {
        return Err(missing.to_owned());
    }
    Ok(text)
}

fn request(tool: AgentTool, input: Value) -> Result<Request, String> {
    let mut arguments: Arguments = if input.is_null() {
        Arguments::default()
    } else {
        serde_json::from_value(input).map_err(|error| error.to_string())?
    };
    let environment = arguments.environment.take();
    let asked = match tool {
        AgentTool::Spawn => Request::Spawn {
            agent: arguments.agent()?,
            model: arguments.model()?,
            worktree: given(arguments.worktree.as_deref()).map(str::to_owned),
            title: given(arguments.title.as_deref()).map(str::to_owned),
            task: filled(arguments.task, NEEDS_TASK)?,
        },
        AgentTool::Wait => Request::Wait {
            target: arguments.id()?,
            timeout_secs: POLL_SECS,
        },
        AgentTool::Read => Request::Read {
            target: arguments.id()?,
            lines: arguments.lines.unwrap_or(DEFAULT_READ_LINES),
        },
        AgentTool::Send => Request::Send {
            to: arguments.id()?,
            body: filled(arguments.message, NEEDS_MESSAGE)?,
        },
        AgentTool::Close => Request::Close(CloseOrder {
            target: CloseTarget::Agent(arguments.id()?),
            when_working: WhenWorking::Refuse,
            worktree: WorktreeFate::Keep,
        }),
        AgentTool::List => Request::List,
    };
    Ok(elsewhere(environment, asked))
}

pub(super) fn worker_schemas() -> impl Iterator<Item = Value> {
    AgentTool::ALL.into_iter().map(schema)
}

pub(super) fn worker_request(name: &str, given: Value) -> Option<Result<Request, String>> {
    AgentTool::named(name).map(|tool| request(tool, given))
}

pub(super) fn run_worker_tool(bus: &impl Bus, request: &Request) -> (String, bool) {
    match bus.ask(request.clone()) {
        Ok(Response::Error(error)) => (error.message, true),
        Ok(Response::TimedOut) => (STILL_WORKING.to_owned(), false),
        Ok(response) => (render_answer(request, &response), false),
        Err(message) => (message, true),
    }
}
