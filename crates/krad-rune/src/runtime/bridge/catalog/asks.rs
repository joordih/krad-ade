use krad_client::{InProcess, RuntimeClient};
use krad_protocol::{Answer, Command, Reply};
use std::{sync::mpsc, thread, time::Duration};

use crate::{
    runtime::bridge::{Bridge, Request},
    ui::Load,
};

const WAIT: Duration = Duration::from_secs(20);
const THREAD: &str = "rune-ask";
const UNEXPECTED: &str = "The runtime sent an unexpected answer.";
const OFFLINE: &str = "Runtime unavailable";

type Deliver = Box<dyn FnOnce(Result<Answer, String>) + Send>;

pub(in crate::runtime::bridge) struct Ask {
    command: Command,
    pub(in crate::runtime::bridge) deliver: Deliver,
}

fn answered(client: &InProcess, command: Command) -> Result<Answer, String> {
    let (reply, answer) = client.handle().send_asking(client.next_request(), command);
    if let Reply::Refused { message, .. } = reply
        .wait_timeout(WAIT)
        .map_err(|error| error.to_string())?
    {
        return Err(message);
    }
    match answer
        .wait_timeout(WAIT)
        .map_err(|error| error.to_string())?
    {
        Answer::Failed { message, .. } => Err(message),
        answer => Ok(answer),
    }
}

impl Ask {
    pub(in crate::runtime::bridge) fn start(self, client: &InProcess) {
        let client = client.clone();
        drop(
            thread::Builder::new()
                .name(THREAD.to_owned())
                .spawn(move || (self.deliver)(answered(&client, self.command))),
        );
    }
}

impl Bridge {
    pub(crate) fn ask<T: Send + 'static>(
        &self,
        command: Command,
        read: impl FnOnce(Answer) -> Option<T> + Send + 'static,
    ) -> Load<T> {
        let (sender, receiver) = mpsc::channel();
        let deliver = Box::new(move |answer: Result<Answer, String>| {
            let result = answer.and_then(|answer| read(answer).ok_or_else(|| UNEXPECTED.into()));
            sender.send(result).unwrap_or_default();
        });
        let sent = self.link.as_ref().is_some_and(|link| {
            link.send
                .send(Request::Ask(Box::new(Ask { command, deliver })))
                .is_ok()
        });
        if sent {
            Load::Pending(receiver)
        } else {
            Load::Failed(OFFLINE.into())
        }
    }
}
