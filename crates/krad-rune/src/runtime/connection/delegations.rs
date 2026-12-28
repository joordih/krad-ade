use futures::{executor::block_on, StreamExt as _};
use krad_domain::agents_api::{ErrorCode, Request, Response};
use krad_runtime::{Delegated, RuntimeHandle};
use std::sync::mpsc::{channel, Receiver, SendError};
use std::{io, thread};

const THREAD: &str = "krad-rune-delegations";
const UNSUPPORTED: &str = "This Krad window does not support that request yet.";

pub(super) fn answer(handle: &RuntimeHandle) -> io::Result<Receiver<Delegated>> {
    let mut incoming = handle.delegate_bus();
    let (tools, tool_asks) = channel();
    thread::Builder::new()
        .name(THREAD.to_owned())
        .spawn(move || {
            while let Some(delegated) = block_on(incoming.next()) {
                let unserved = if is_for_tools(&delegated.request) {
                    tools.send(delegated).err().map(|SendError(asked)| asked)
                } else {
                    Some(delegated)
                };
                if unserved.is_some_and(|asked| asked.reply.send(unsupported()).is_err()) {
                    break;
                }
            }
        })?;
    Ok(tool_asks)
}

const fn is_for_tools(request: &Request) -> bool {
    matches!(request, Request::Tools | Request::ExtensionTool { .. })
}

fn unsupported() -> Response {
    Response::error(ErrorCode::Unsupported, UNSUPPORTED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_requests_about_tools_wait_for_the_window() {
        assert!(is_for_tools(&Request::Tools));
        assert!(is_for_tools(&Request::ExtensionTool {
            name: "ext_docker_list-containers".into(),
            arguments: serde_json::Value::Null,
        }));
        assert!(!is_for_tools(&Request::List));
        assert!(matches!(
            unsupported(),
            Response::Error(error) if error.code == ErrorCode::Unsupported
        ));
    }
}
