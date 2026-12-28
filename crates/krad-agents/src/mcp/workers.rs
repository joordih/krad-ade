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
const ROLE_LABEL: &str = "Your role: ";
const NEEDS_ID: &str = "This tool needs the id agent_spawn returned";
const INVALID_MODEL: &str = "That is not a model name";
const STILL_WORKING: &str =
    "It is still working, or waits for the user's permission: agent_list tells which. Krad sends you its result in a new message when it finishes.";

const fn description(tool: AgentTool) -> &'static str {
    match tool {
            AgentTool::Spawn => "Start another coding agent as your subagent. Call it as soon as the user asks for a subagent, for another agent, harness or model to do something, or for work shared among agents or roles they describe, without explaining it first. Never call it for work the user did not ask to delegate, nor for a role they did not ask for. Call it once per task: start independent tasks together, and start one that needs another's result, such as a review of finished work, once that result has arrived. Returns the subagent's id as soon as it has started; Krad sends you its result in a new message when it finishes.",
            AgentTool::Wait => "Tell whether a subagent has finished, without waiting for it. Only for when the user asks: Krad tells you by itself when one finishes.",
            AgentTool::Read => "Read the latest lines of a subagent's conversation. Reading one that has finished takes its result and may close it; its conversation is kept.",
            AgentTool::Send => "Send a subagent another message: to steer it while it works, which it takes as soon as its harness allows, or to have it go on after it finished.",
            AgentTool::Close => "Close a subagent. One that is still working is left alone unless stop is true, which stops its turn first: use it when the user wants it stopped. Its conversation and files are kept.",
            AgentTool::List => "List the agents you can see with their ids and states, such as working, waiting for the user or done.",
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
                "title": {"type": "string", "description": "What it does in a few words, in the user's language; the user sees it as the subagent's name. Left out, the role names it, or else the task's first line"},
                "role": {"type": "string", "description": "The role the user gave it, in their words and with what they said about it, such as security reviewer who only reports. Any role works; leave it out when they gave none"},
                "task": {"type": "string", "description": "Everything the subagent needs, since it does not see this conversation: the goal, the paths, what to hand back and, when it builds on another subagent, that one's result"},
                "model": {"type": "string", "description": "The model as the user wrote it, such as gpt 6 luna; leave it out when they named none"},
                "agent": {"type": "string", "description": "The harness the user named: claude, codex, opencode, antigravity (Gemini), gateway or the id of an ACP agent. Leave it out when they named none: Krad uses the one that offers the model, or yours"},
                "worktree": {"type": "string", "description": "Name of a new git worktree with a branch of its own to work in. Give each subagent a different one when they edit the same repository at once, or when each delivers its own branch or pull request; it stays a subagent of this chat"},
            }),
            &["task"],
        ),
        AgentTool::Wait => (json!({"id": id}), &["id"]),
        AgentTool::Close => (
            json!({
                "id": id,
                "stop": {"type": "boolean", "description": "Stop it even if it is still working; false when left out"},
            }),
            &["id"],
        ),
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
    role: Option<String>,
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
    #[serde(default)]
    stop: bool,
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

    fn title(&self) -> Option<String> {
        given(self.title.as_deref())
            .or_else(|| given(self.role.as_deref()))
            .map(str::to_owned)
    }

    fn briefed_task(&self) -> Result<String, String> {
        let task = filled(self.task.clone(), NEEDS_TASK)?;
        Ok(match given(self.role.as_deref()) {
            Some(role) => format!("{ROLE_LABEL}{role}\n\n{task}"),
            None => task,
        })
    }

    const fn when_working(&self) -> WhenWorking {
        if self.stop {
            WhenWorking::CancelTurn
        } else {
            WhenWorking::Refuse
        }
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
            title: arguments.title(),
            task: arguments.briefed_task()?,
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
            when_working: arguments.when_working(),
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
