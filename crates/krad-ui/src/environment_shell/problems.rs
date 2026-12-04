use gpui_kit::{App, Context};
use krad_domain::ToastKind;
use krad_protocol::{Command, ErrorCode, Problem, Reply};

use super::EnvironmentShell;

pub(in crate::environment_shell) const fn toast_kind(code: ErrorCode) -> ToastKind {
    match code {
        ErrorCode::Busy | ErrorCode::AlreadyAnswered => ToastKind::Warning,
        ErrorCode::Unsupported
        | ErrorCode::NotFound
        | ErrorCode::Invalid
        | ErrorCode::Unavailable
        | ErrorCode::Forbidden
        | ErrorCode::Failed
        | ErrorCode::Unknown => ToastKind::Error,
    }
}

impl EnvironmentShell {
    pub(super) fn problem_heard(&mut self, problem: Problem) {
        tracing::debug!(scope = ?problem.scope, code = ?problem.code, "the runtime reported a problem");
        self.push_toast(toast_kind(problem.code), problem.message);
    }

    pub(super) fn send_checked(&self, command: Command, cx: &mut Context<Self>) {
        let pending = self
            .runtime
            .client
            .send_as(self.runtime.client.next_request(), command);
        cx.spawn(async move |this, cx| {
            let Ok(Reply::Refused { code, message }) = pending.await else {
                return;
            };
            this.update(cx, |shell, cx| shell.toast(toast_kind(code), &message, cx))
                .unwrap_or_default();
        })
        .detach();
    }

    pub(super) fn send_checked_app(&self, command: Command, cx: &mut App) {
        let pending = self
            .runtime
            .client
            .send_as(self.runtime.client.next_request(), command);
        let Some(this) = self.self_ref.clone() else {
            drop(pending);
            return;
        };
        cx.spawn(async move |cx| {
            let Ok(Reply::Refused { code, message }) = pending.await else {
                return;
            };
            this.update(cx, |shell, cx| shell.toast(toast_kind(code), &message, cx))
                .unwrap_or_default();
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_problem_the_user_can_wait_out_is_a_warning_and_the_rest_are_errors() {
        assert_eq!(toast_kind(ErrorCode::Busy), ToastKind::Warning);
        assert_eq!(toast_kind(ErrorCode::Unavailable), ToastKind::Error);
    }
}
