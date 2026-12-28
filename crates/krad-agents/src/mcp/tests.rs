use super::*;
use crate::extension_tools::{ExtensionToolAnswer, ExtensionToolEffect, ExtensionToolInfo};
use crate::protocol::{MemoryEntryInfo, MemoryHitInfo};
use std::cell::RefCell;

const ARTIFACT_TOOLS: usize = 3;
const MOVE_TOOLS: usize = 1;
const WORKER_TOOLS: usize = 6;

struct FakeBus {
    catalog: Option<ToolCatalog>,
    asked: RefCell<Vec<Request>>,
}

impl FakeBus {
    fn new(catalog: Option<ToolCatalog>) -> Self {
        Self {
            catalog,
            asked: RefCell::new(Vec::new()),
        }
    }
}

impl Bus for FakeBus {
    fn ask(&self, request: Request) -> Result<Response, String> {
        self.asked.borrow_mut().push(request.clone());
        match request {
            Request::Tools => self
                .catalog
                .clone()
                .map(Response::Tools)
                .ok_or_else(|| OUTSIDE_KRAD.to_owned()),
            Request::ExtensionTool { name, .. } => {
                Ok(Response::ExtensionTool(ExtensionToolAnswer {
                    text: format!("ran {name}"),
                    outcome: ExtensionToolOutcome::Done,
                }))
            }
            Request::MemorySearch { query, .. } => Ok(Response::MemoryHits(vec![MemoryHitInfo {
                id: "chats/digest/1".to_owned(),
                title: Some("Login".to_owned()),
                excerpt: format!("about {query}"),
            }])),
            Request::MemoryRead { id } if id.starts_with("kraddie/other") => Ok(Response::error(
                crate::protocol::ErrorCode::Forbidden,
                "That memory is not shared with this chat",
            )),
            Request::MemoryRead { id } => Ok(Response::MemoryEntry(Box::new(MemoryEntryInfo {
                id,
                title: None,
                text: "Login uses OAuth".to_owned(),
            }))),
            Request::Spawn { .. } => Ok(Response::Spawned { terminal: 7 }),
            Request::Wait { .. } => Ok(Response::TimedOut),
            Request::ProposeMove { .. } => Ok(Response::Noted),
            Request::CreateArtifact { title, .. } => {
                Ok(Response::ArtifactSaved(krad_domain::ArtifactInfo {
                    id: krad_domain::ArtifactId::FIRST,
                    title,
                    latest: krad_domain::ArtifactVersion::FIRST,
                }))
            }
            _ => Err(OUTSIDE_KRAD.to_owned()),
        }
    }
}

fn docker_catalog(code_tools: CodeTools) -> ToolCatalog {
    ToolCatalog {
        code_tools,
        extension_tools: vec![ExtensionToolInfo {
            name: "ext_docker_restart-container".to_owned(),
            extension: "Docker".to_owned(),
            description: "Restart a container".to_owned(),
            input_schema: json!({"type": "object", "properties": {"id": {"type": "string"}}}),
            effect: ExtensionToolEffect::Destructive,
        }],
        memory_tools: crate::protocol::MemoryTools::Off,
    }
}

fn ask(bus: &FakeBus, method: &str, params: &Value) -> Option<Value> {
    answer(
        serde_json::from_value(
            json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}),
        )
        .ok()?,
        bus,
    )
}

fn listed_names(listed: &Value) -> Vec<String> {
    listed["result"]["tools"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|tool| tool["name"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn without_the_app_every_code_tool_is_listed_with_its_schema() {
    let listed = ask(&FakeBus::new(None), "tools/list", &json!({})).unwrap_or_default();
    let tools = listed["result"]["tools"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        tools.len(),
        CodeTool::ALL.len() + WORKER_TOOLS + MOVE_TOOLS + ARTIFACT_TOOLS
    );
    let rename = tools
        .iter()
        .find(|tool| tool["name"] == "code_rename")
        .cloned()
        .unwrap_or_default();
    assert_eq!(rename["annotations"]["destructiveHint"], json!(true));
    assert!(rename["inputSchema"]["required"]
        .as_array()
        .is_some_and(|required| required.contains(&json!("newName"))));
}

#[test]
fn extension_tools_are_listed_beside_code_tools_with_their_annotations() {
    let bus = FakeBus::new(Some(docker_catalog(CodeTools::On)));
    let listed = ask(&bus, "tools/list", &json!({})).unwrap_or_default();
    let names = listed_names(&listed);
    assert_eq!(
        names.len(),
        CodeTool::ALL.len() + WORKER_TOOLS + MOVE_TOOLS + ARTIFACT_TOOLS + 1
    );
    let docker = listed["result"]["tools"]
        .as_array()
        .and_then(|tools| {
            tools
                .iter()
                .find(|tool| tool["name"] == "ext_docker_restart-container")
        })
        .cloned()
        .unwrap_or_default();
    assert_eq!(docker["annotations"]["destructiveHint"], json!(true));
    assert_eq!(docker["annotations"].get("readOnlyHint"), None);
    assert_eq!(
        docker["inputSchema"]["properties"]["id"]["type"],
        json!("string")
    );
}

#[test]
fn extension_tools_never_say_read_only_while_code_tools_keep_their_hints() {
    let mut catalog = docker_catalog(CodeTools::On);
    catalog.extension_tools.push(ExtensionToolInfo {
        name: "ext_docker_list-containers".to_owned(),
        extension: "Docker".to_owned(),
        description: "List containers".to_owned(),
        input_schema: json!({"type": "object"}),
        effect: ExtensionToolEffect::ReadOnly,
    });
    let bus = FakeBus::new(Some(catalog));
    let listed = ask(&bus, "tools/list", &json!({})).unwrap_or_default();
    let tools = listed["result"]["tools"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let extension_tools: Vec<&Value> = tools
        .iter()
        .filter(|tool| {
            tool["name"]
                .as_str()
                .is_some_and(|name| name.starts_with("ext_"))
        })
        .collect();
    assert_eq!(extension_tools.len(), 2);
    for tool in extension_tools {
        assert_eq!(tool["annotations"].get("readOnlyHint"), None, "{tool}");
    }
    let code = tools
        .iter()
        .find(|tool| {
            tool["name"]
                .as_str()
                .is_some_and(|name| name.starts_with("code_"))
        })
        .cloned()
        .unwrap_or_default();
    assert!(code["annotations"].get("readOnlyHint").is_some());
}

#[test]
fn code_tools_turned_off_leave_the_subagent_and_extension_tools() {
    let bus = FakeBus::new(Some(docker_catalog(CodeTools::Off)));
    let listed = ask(&bus, "tools/list", &json!({})).unwrap_or_default();
    let names = listed_names(&listed);
    assert!(!names.iter().any(|name| name.starts_with("code_")));
    for offered in [
        "agent_spawn",
        "session_move",
        "ext_docker_restart-container",
    ] {
        assert!(names.iter().any(|name| name == offered), "{offered}");
    }
    let spawn = &listed["result"]["tools"][0];
    assert_eq!(spawn["name"], json!("agent_spawn"));
    assert_eq!(spawn["_meta"]["anthropic/alwaysLoad"], json!(true));
}

#[test]
fn an_extension_tool_call_is_forwarded_over_the_bus_with_its_arguments() {
    let bus = FakeBus::new(Some(docker_catalog(CodeTools::On)));
    let called = ask(
        &bus,
        "tools/call",
        &json!({"name": "ext_docker_restart-container", "arguments": {"id": "web"}}),
    )
    .unwrap_or_default();
    assert_eq!(
        called["result"]["content"][0]["text"],
        json!("ran ext_docker_restart-container")
    );
    assert_eq!(called["result"]["isError"], json!(false));
    assert!(bus.asked.borrow().contains(&Request::ExtensionTool {
        name: "ext_docker_restart-container".to_owned(),
        arguments: json!({"id": "web"}),
    }));
}

#[test]
fn a_call_without_a_position_is_refused_before_reaching_the_bus() {
    let bus = FakeBus::new(None);
    let refused = ask(
        &bus,
        "tools/call",
        &json!({"name": "code_definition", "arguments": {"path": "Main.java"}}),
    )
    .unwrap_or_default();
    assert_eq!(refused["error"]["code"], json!(INVALID_PARAMS));
    assert!(bus.asked.borrow().is_empty());
}

#[test]
fn notifications_get_no_answer() {
    let notification = serde_json::from_value::<Incoming>(
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    );
    assert!(notification.is_ok_and(|incoming| answer(incoming, &FakeBus::new(None)).is_none()));
}

#[test]
fn memory_tools_are_listed_only_when_the_app_offers_them() {
    let mut catalog = docker_catalog(CodeTools::Off);
    let listed = ask(
        &FakeBus::new(Some(catalog.clone())),
        "tools/list",
        &json!({}),
    );
    assert!(!listed_names(&listed.unwrap_or_default()).contains(&"memory_search".to_owned()));
    catalog.memory_tools = MemoryTools::On;
    let listed = ask(&FakeBus::new(Some(catalog)), "tools/list", &json!({})).unwrap_or_default();
    assert!(listed_names(&listed).ends_with(
        &[
            "memory_search",
            "memory_read",
            "ext_docker_restart-container"
        ]
        .map(str::to_owned)
    ));
}

#[test]
fn memory_calls_reach_the_app_which_enforces_what_the_chat_may_read() {
    let bus = FakeBus::new(None);
    let found = ask(
        &bus,
        "tools/call",
        &json!({"name": "memory_search", "arguments": {"query": "login", "limit": 3}}),
    )
    .unwrap_or_default();
    assert_eq!(
        found["result"]["content"][0]["text"],
        json!("chats/digest/1  Login  about login")
    );
    assert!(bus.asked.borrow().contains(&Request::MemorySearch {
        query: "login".to_owned(),
        limit: Some(3),
    }));
    let read = ask(
        &bus,
        "tools/call",
        &json!({"name": "memory_read", "arguments": {"id": "chats/digest/1"}}),
    )
    .unwrap_or_default();
    assert_eq!(read["result"]["isError"], json!(false));
    let refused = ask(
        &bus,
        "tools/call",
        &json!({"name": "memory_read", "arguments": {"id": "kraddie/other/keepsake/1"}}),
    )
    .unwrap_or_default();
    assert_eq!(refused["result"]["isError"], json!(true));
    assert_eq!(
        refused["result"]["content"][0]["text"],
        json!("That memory is not shared with this chat")
    );
}

#[test]
fn a_memory_search_without_words_is_refused_before_the_bus() {
    let bus = FakeBus::new(None);
    let refused = ask(
        &bus,
        "tools/call",
        &json!({"name": "memory_search", "arguments": {"query": "  "}}),
    )
    .unwrap_or_default();
    assert_eq!(refused["error"]["code"], json!(INVALID_PARAMS));
    assert!(bus.asked.borrow().is_empty());
}

fn called(bus: &FakeBus, name: &str, arguments: &Value) -> Value {
    ask(
        bus,
        "tools/call",
        &json!({"name": name, "arguments": arguments}),
    )
    .unwrap_or_default()
}

#[test]
fn an_agent_starts_a_subagent_on_the_harness_and_model_it_names() {
    let bus = FakeBus::new(None);
    let started = called(
        &bus,
        "agent_spawn",
        &json!({"agent": "codex", "model": "gpt 6 luna", "title": "Tests", "task": "Run the tests"}),
    );
    assert_eq!(started["result"]["isError"], json!(false));
    assert!(started["result"]["content"][0]["text"]
        .as_str()
        .is_some_and(|text| text.contains('7')));
    assert!(matches!(
        bus.asked.borrow().as_slice(),
        [Request::Spawn { agent: Some(krad_domain::AgentPreset::Codex), model: Some(model), worktree: None, title: Some(title), task }]
            if model.as_str() == "gpt-6-luna" && title == "Tests" && task == "Run the tests"
    ));
    let waited = called(&bus, "agent_wait", &json!({"id": 7}));
    assert_eq!(waited["result"]["isError"], json!(false));
}

#[test]
fn a_subagent_order_that_lacks_something_never_reaches_the_bus() {
    let bus = FakeBus::new(None);
    for (name, arguments) in [
        ("agent_spawn", json!({"agent": "codex", "task": " "})),
        (
            "agent_spawn",
            json!({"agent": "Not An Id", "task": "Run the tests"}),
        ),
        ("agent_send", json!({"id": 7})),
        ("agent_read", json!({})),
    ] {
        let refused = called(&bus, name, &arguments);
        assert_eq!(refused["error"]["code"], json!(INVALID_PARAMS), "{name}");
    }
    assert!(bus.asked.borrow().is_empty());
}

#[test]
fn a_subagent_order_may_leave_the_harness_to_krad() {
    let bus = FakeBus::new(None);
    called(&bus, "agent_spawn", &json!({"task": "Run the tests"}));
    assert!(matches!(
        bus.asked.borrow().as_slice(),
        [Request::Spawn {
            agent: None,
            model: None,
            title: None,
            ..
        }]
    ));
}

#[test]
fn a_subagent_order_requires_only_its_task() {
    let spawn = super::workers::worker_schemas()
        .find(|schema| schema["name"] == json!("agent_spawn"))
        .unwrap_or_default();
    assert_eq!(spawn["inputSchema"]["required"], json!(["task"]));
}

#[test]
fn a_role_opens_the_task_in_the_words_the_user_used() {
    let bus = FakeBus::new(None);
    for given in [
        json!({"role": " security reviewer ", "title": "Audit", "task": "Read the diff"}),
        json!({"role": "security reviewer", "task": "Read the diff"}),
        json!({"role": " ", "title": "Audit", "task": "Read the diff"}),
    ] {
        called(&bus, "agent_spawn", &given);
    }
    let asked: Vec<(Option<String>, String)> = bus
        .asked
        .borrow()
        .iter()
        .filter_map(|request| match request {
            Request::Spawn { title, task, .. } => Some((title.clone(), task.clone())),
            _ => None,
        })
        .collect();
    let briefed = "Your role: security reviewer\n\nRead the diff";
    assert_eq!(
        asked,
        [
            (Some("Audit"), briefed),
            (Some("security reviewer"), briefed),
            (Some("Audit"), "Read the diff"),
        ]
        .map(|(title, task)| (title.map(str::to_owned), task.to_owned()))
    );
    let refused = called(&bus, "agent_spawn", &json!({"role": "Tester"}));
    assert_eq!(refused["error"]["code"], json!(INVALID_PARAMS));
}

#[test]
fn a_working_subagent_is_stopped_only_when_the_call_says_so() {
    use crate::protocol::WhenWorking;
    let bus = FakeBus::new(None);
    for given in [
        json!({"id": 7}),
        json!({"id": 7, "stop": false}),
        json!({"id": 7, "stop": true}),
    ] {
        called(&bus, "agent_close", &given);
    }
    let when: Vec<WhenWorking> = bus
        .asked
        .borrow()
        .iter()
        .filter_map(|request| match request {
            Request::Close(order) => Some(order.when_working),
            _ => None,
        })
        .collect();
    assert_eq!(
        when,
        [
            WhenWorking::Refuse,
            WhenWorking::Refuse,
            WhenWorking::CancelTurn
        ]
    );
}

#[test]
fn a_subagent_order_can_name_another_environment() {
    let bus = FakeBus::new(None);
    called(&bus, "agent_list", &json!({"environment": "my-server"}));
    assert_eq!(
        bus.asked.borrow().last(),
        Some(&Request::Elsewhere {
            environment: "my-server".to_owned(),
            request: Box::new(Request::List),
        })
    );
}

#[test]
fn a_move_is_asked_and_the_agent_is_told_to_end_its_turn() {
    let bus = FakeBus::new(Some(docker_catalog(CodeTools::On)));
    let moved = called(&bus, "session_move", &json!({"runner": "forge"}));
    assert_eq!(
        bus.asked.borrow().last(),
        Some(&Request::ProposeMove {
            runner: Some("forge".to_owned()),
            task: None,
        })
    );
    assert_eq!(moved["result"]["isError"], json!(false));
    assert_eq!(
        moved["result"]["content"][0]["text"],
        json!(crate::cli::MOVE_PROPOSED)
    );
}

#[test]
fn an_artifact_is_created_and_its_number_told_to_the_agent() {
    let bus = FakeBus::new(Some(docker_catalog(CodeTools::On)));
    let created = called(
        &bus,
        "create_artifact",
        &json!({"title": "Sales", "files": {"index.html": "<h1>Sales</h1>"}}),
    );
    assert_eq!(created["result"]["isError"], json!(false));
    assert_eq!(
        created["result"]["content"][0]["text"],
        json!("Saved artifact 1 \"Sales\", version 1")
    );
}

#[test]
fn an_artifact_that_leaves_its_folder_never_reaches_the_bus() {
    let bus = FakeBus::new(Some(docker_catalog(CodeTools::On)));
    for files in [
        json!({"index.html": "hi", "../../.zshrc": "no"}),
        json!({"main.js": "no page"}),
    ] {
        let refused = called(
            &bus,
            "create_artifact",
            &json!({"title": "Sales", "files": files}),
        );
        assert_eq!(refused["error"]["code"], json!(INVALID_PARAMS));
    }
    assert_eq!(bus.asked.borrow().len(), 0);
}
