use futures::future::BoxFuture;
use futures::FutureExt as _;
use gpui_kit::App;
use krad_client::{Answer as KradAnswer, ClientError};
use krad_domain::CloudRunnerId;
use krad_protocol::{Answer, Command, RequestId};
use std::future::Future;

use super::RuntimeLink;

impl RuntimeLink {
    pub(in crate::environment_shell) fn ask(
        &self,
        command: Command,
        cx: &mut App,
    ) -> impl Future<Output = Result<Answer, ClientError>> + 'static {
        self.ask_as(self.client.next_request(), command, cx)
    }

    pub(in crate::environment_shell) fn ask_as(
        &self,
        request: RequestId,
        command: Command,
        _cx: &mut App,
    ) -> BoxFuture<'static, Result<Answer, ClientError>> {
        asked(self.client.ask_as(request, command))
    }

    pub(in crate::environment_shell) fn ask_runner(
        &self,
        runner: CloudRunnerId,
        command: Command,
        cx: &mut App,
    ) -> BoxFuture<'static, Result<Answer, ClientError>> {
        let client = self.view.read(cx).remotes.client(runner);
        let Some(client) = client else {
            return futures::future::ready(Err(ClientError::Stopped)).boxed();
        };
        asked(client.ask(command))
    }
}

fn asked(answer: KradAnswer<Answer>) -> BoxFuture<'static, Result<Answer, ClientError>> {
    async move {
        match answer.await? {
            Answer::Failed { code, message } => Err(ClientError::Failed { code, message }),
            answer => Ok(answer),
        }
    }
    .boxed()
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::executor::block_on;
    use krad_protocol::{ErrorCode, FoundMentions};

    #[test]
    fn failed_answers_surface_as_client_errors() {
        let found = Answer::Mentions(FoundMentions::default());
        let ok = asked(futures::future::ready(Ok(found.clone())).boxed());
        assert_eq!(block_on(ok), Ok(found));
        let failed = asked(
            futures::future::ready(Ok(Answer::failed(ErrorCode::NotFound, "missing"))).boxed(),
        );
        assert_eq!(
            block_on(failed),
            Err(ClientError::Failed {
                code: ErrorCode::NotFound,
                message: "missing".to_owned(),
            })
        );
    }
}
