use futures::{executor::block_on, StreamExt as _};
use krad_domain::agents_api::{ErrorCode, Request, Response, ToolCatalog};
use krad_runtime::{Delegated, RuntimeHandle};
use std::{io, thread};

const THREAD: &str = "krad-rune-delegations";
const UNSUPPORTED: &str = "This Krad window does not support that request yet.";

pub(super) fn answer(handle: &RuntimeHandle) -> io::Result<()> {
    let mut incoming = handle.delegate_bus();
    thread::Builder::new()
        .name(THREAD.to_owned())
        .spawn(move || {
            while let Some(Delegated { request, reply, .. }) = block_on(incoming.next()) {
                if reply.send(response(&request)).is_err() {
                    break;
                }
            }
        })
        .map(drop)
}

fn response(request: &Request) -> Response {
    match request {
        Request::Tools => Response::Tools(ToolCatalog::default()),
        _ => Response::error(ErrorCode::Unsupported, UNSUPPORTED),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_the_window_cannot_serve_is_refused_at_once() {
        assert!(matches!(
            response(&Request::List),
            Response::Error(error) if error.code == ErrorCode::Unsupported
        ));
        assert_eq!(
            response(&Request::Tools),
            Response::Tools(ToolCatalog::default())
        );
    }
}
