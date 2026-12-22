use serde::Deserialize;
use serde_json::{json, Value};

use super::Bus;
use crate::cli::MOVE_PROPOSED;
use crate::protocol::{Request, Response};

const NAME: &str = "session_move";
const DESCRIPTION: &str = "Ask the user to move this session to one of their cloud runners. It only asks: nothing moves unless they agree, and then once your turn ends. Use it only when the user wants the session on a cloud runner.";

#[derive(Default, Deserialize)]
struct Arguments {
    #[serde(default)]
    runner: Option<String>,
    #[serde(default)]
    task: Option<String>,
}

pub(super) fn move_schema() -> Value {
    json!({
        "name": NAME,
        "description": DESCRIPTION,
        "inputSchema": {"type": "object", "properties": {
            "runner": {"type": "string", "description": "Name of the cloud runner; leave it out when there is only one"},
            "task": {"type": "string", "description": "What to go on with once the session runs there"},
        }, "required": []},
        "annotations": {"readOnlyHint": false, "destructiveHint": false},
    })
}

pub(super) fn move_request(name: &str, given: Value) -> Option<Result<Request, String>> {
    if name != NAME {
        return None;
    }
    let arguments = if given.is_null() {
        Ok(Arguments::default())
    } else {
        serde_json::from_value::<Arguments>(given).map_err(|error| error.to_string())
    };
    Some(arguments.map(|arguments| Request::ProposeMove {
        runner: arguments.runner,
        task: arguments.task,
    }))
}

pub(super) fn run_move(bus: &impl Bus, request: Request) -> (String, bool) {
    match bus.ask(request) {
        Ok(Response::Error(error)) => (error.message, true),
        Ok(_) => (MOVE_PROPOSED.to_owned(), false),
        Err(message) => (message, true),
    }
}
