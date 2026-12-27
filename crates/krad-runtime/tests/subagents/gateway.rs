use super::support::{Lead, TestResult};
use super::tools::Tools;
use krad_domain::{AgentPreset, GatewayKey, TerminalId};
use krad_protocol::{Command, EventKind, GatewayCommand, GatewayState};
use serde_json::json;
use std::error::Error;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver, Sender};

const MODELS: &str = r#"{"object":"list","data":[{"id":"mistral/large-4","object":"model","owned_by":"mistral"},{"id":"google/gemini-3-pro","object":"model","owned_by":"google"}]}"#;
const ANSWER: &str = concat!(
    r#"data: {"choices":[{"index":0,"delta":{"content":"It holds."},"finish_reason":"stop"}]}"#,
    "\n\ndata: [DONE]\n\n"
);
const CONFIG_VAR: &str = "XDG_CONFIG_HOME";
const KEY: &str = "sk-subagents-test";

fn serve_one(mut stream: TcpStream, asked: &Sender<String>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        if line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let (kind, answer) = if first.starts_with("GET") {
        ("application/json", MODELS)
    } else {
        asked
            .send(String::from_utf8_lossy(&body).into_owned())
            .unwrap_or_default();
        ("text/event-stream", ANSWER)
    };
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
        answer.len()
    )
}

fn serve() -> Result<(String, Receiver<String>), Box<dyn Error>> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let url = format!("http://{}", listener.local_addr()?);
    let (asked, bodies) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            serve_one(stream, &asked).unwrap_or_default();
        }
    });
    Ok((url, bodies))
}

#[test]
fn a_gateway_subagent_runs_the_role_on_the_model_the_user_named() -> TestResult {
    let config = std::env::temp_dir().join(format!(
        "krad-subagents-config-{}",
        krad_chat::new_session_id().as_str()
    ));
    std::env::set_var(CONFIG_VAR, &config);
    let mut lead = Lead::start("gateway")?;
    let mut tools = Tools::of_the_lead(&lead.handle)?;
    let unreached = tools.call(
        "agent_spawn",
        &json!({"agent": "gateway", "title": "Check", "task": "Check it"}),
    )?;
    assert!(unreached.failed && unreached.text.contains("Gateway is not reachable"));
    assert_eq!(lead.data()?.nodes.len(), 1);

    let (url, bodies) = serve()?;
    lead.accepted(Command::Gateway(GatewayCommand::Check {
        url: Some(url.parse()?),
        key: GatewayKey::parse(KEY),
    }))?;
    lead.until(|kind| {
        matches!(
            kind,
            EventKind::GatewayChanged {
                state: GatewayState::Ready { .. }
            }
        )
    })?;
    let unknown = tools.call(
        "agent_spawn",
        &json!({"agent": "gateway", "model": "llama", "title": "Check", "task": "Check it"}),
    )?;
    assert!(unknown.failed && unknown.text.contains("mistral/large-4"));

    for (given, model) in [
        (
            json!({"agent": "gateway", "model": "large 4", "role": "Skeptic", "task": "Check it"}),
            "mistral/large-4",
        ),
        (
            json!({"model": "gemini 3 pro", "role": "Skeptic", "task": "Check it"}),
            "google/gemini-3-pro",
        ),
    ] {
        let worker = TerminalId(tools.call("agent_spawn", &given)?.worker()?);
        let data = lead.data()?;
        let node = data
            .nodes
            .iter()
            .find(|node| node.id == worker)
            .ok_or("the subagent has no node")?;
        assert_eq!(node.harness, Some(AgentPreset::Gateway));
        assert_eq!(
            node.choice.model.as_ref().map(krad_domain::ModelId::as_str),
            Some(model)
        );
        let asked = bodies.recv()?;
        assert!(asked.contains(&format!("\"{model}\"")), "{asked}");
        assert!(asked.contains("Your role: Skeptic"), "{asked}");
        lead.until_reported(&[worker.0])?;
        assert!(lead
            .messages(worker)?
            .iter()
            .any(|message| message.text == "It holds."));
    }
    drop(std::fs::remove_dir_all(config));
    Ok(())
}
